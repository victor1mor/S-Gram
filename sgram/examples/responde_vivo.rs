use std::env;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use sgram_client::Client;
use sgram_client::client::UpdatesConfiguration;
use sgram_client::media::Attribute;
use sgram_client::message::InputMessage;
use sgram_client::update::Update;
use sgram_mtsender::SenderPool;
use sgram_session::storages::SqliteSession;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let live = env::var("SGRAM_LIVE").unwrap_or_default();
    let tg_id_str = env::var("TG_ID").unwrap_or_default();
    let conta_a_str = env::var("SGRAM_CONTA_A").unwrap_or_default();
    let permitido_str = env::var("SGRAM_PERMITIDO").unwrap_or_default();

    if live != "yes"
        || tg_id_str.trim().is_empty()
        || conta_a_str.trim().is_empty()
        || permitido_str.trim().is_empty()
    {
        return Err("defina SGRAM_LIVE=yes, TG_ID, SGRAM_CONTA_A e SGRAM_PERMITIDO".into());
    }

    let caminho_limpo = conta_a_str.trim().trim_matches('"').trim_matches('\'');
    let path = PathBuf::from(caminho_limpo);
    if path.file_name().and_then(|n| n.to_str()) == Some("sgram.session") {
        return Err(
            "recusado: o caminho aponta para a sessão padrão sgram.session do usuário".into(),
        );
    }

    let tg_id: i32 = tg_id_str
        .trim()
        .trim_matches('"')
        .trim_matches('\'')
        .parse()?;

    let username = permitido_str
        .trim()
        .trim_matches('"')
        .trim_matches('\'')
        .trim_start_matches('@');

    let session = Arc::new(SqliteSession::open(&path).await?);
    let SenderPool {
        runner,
        handle,
        updates,
    } = SenderPool::new(session, tg_id);
    let task = tokio::spawn(runner.run());
    let client = Client::new(handle);

    let res: Result<(), Box<dyn std::error::Error>> = async {
        if !client.is_authorized().await? {
            return Err("sessão não autorizada: rode sgram login".into());
        }

        let _ = client.iter_dialogs().next().await;

        let peer = client
            .resolve_username(username)
            .await?
            .ok_or("permitido não encontrado")?;
        let id_permitido = peer.id();
        let ref_permitido = peer
            .to_ref()
            .await
            .ok_or("referência do permitido não encontrada")?;

        let mut stream = client
            .stream_updates(updates, UpdatesConfiguration::default())
            .await?;

        println!("Mande \"sgram-ping\" para a conta de teste pelo seu celular (120 s).");

        let m = match tokio::time::timeout(Duration::from_secs(120), async {
            loop {
                if let Update::NewMessage(m) = stream.next().await?
                    && m.peer_id() == id_permitido
                    && !m.outgoing()
                    && m.text() == "sgram-ping"
                {
                    return Ok::<_, Box<dyn std::error::Error>>(m);
                }
            }
        })
        .await
        {
            Ok(res) => res?,
            Err(_) => return Err("nenhum sgram-ping em 120 s".into()),
        };

        println!("ping recebido do permitido (id da mensagem: {})", m.id());

        let hora = m.date().format(time::macros::format_description!(
            "[hour]:[minute]:[second] UTC"
        ))?;
        let msg_pong = client
            .send_message(
                ref_permitido,
                InputMessage::new()
                    .text(format!("sgram-pong {hora}"))
                    .reply_to(Some(m.id())),
            )
            .await?;
        println!("pong enviado (id da mensagem: {})", msg_pong.id());

        let foto_path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/foto_64.png");
        let up_foto = client.upload_file(foto_path).await?;
        let msg_foto = client
            .send_message(
                ref_permitido,
                InputMessage::new().text("sgram-teste foto").photo(up_foto),
            )
            .await?;
        println!("foto enviada (id da mensagem: {})", msg_foto.id());

        let voz_path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/voz_1s.ogg");
        let up_voz = client.upload_file(voz_path).await?;
        let msg_voz = client
            .send_message(
                ref_permitido,
                InputMessage::new()
                    .text("sgram-teste voz")
                    .document(up_voz)
                    .mime_type("audio/ogg")
                    .attribute(Attribute::Voice {
                        duration: Duration::from_secs(1),
                        waveform: None,
                    }),
            )
            .await?;
        println!("voz enviada (id da mensagem: {})", msg_voz.id());

        println!("F7 concluída.");
        Ok(())
    }
    .await;

    task.abort();
    res
}
