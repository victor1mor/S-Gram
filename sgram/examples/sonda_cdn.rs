use std::env;
use std::path::PathBuf;
use std::sync::Arc;

use sgram_client::Client;
use sgram_client::client::{ClientConfiguration, NoRetries};
use sgram_client::media::Downloadable;
use sgram_mtsender::SenderPool;
use sgram_session::storages::SqliteSession;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let live = env::var("SGRAM_LIVE").unwrap_or_default();
    let tg_id = env::var("TG_ID").unwrap_or_default();
    let conta_a = env::var("SGRAM_CONTA_A").unwrap_or_default();
    let canal = env::var("SGRAM_SONDA_CANAL").unwrap_or_default();

    let tg_id = tg_id.trim().trim_matches(['"', '\'']);
    let conta_a = conta_a.trim().trim_matches(['"', '\'']);
    let canal = canal.trim().trim_matches(['"', '\'']);
    let username = canal.trim_start_matches('@');
    if live != "yes" || tg_id.is_empty() || conta_a.is_empty() || username.is_empty() {
        return Err("defina SGRAM_LIVE=yes, TG_ID, SGRAM_CONTA_A e SGRAM_SONDA_CANAL".into());
    }

    let path = PathBuf::from(conta_a);
    if path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            name.trim_end_matches([' ', '.'])
                .eq_ignore_ascii_case("sgram.session")
        })
    {
        return Err(
            "recusado: o caminho aponta para a sessão padrão sgram.session do usuário".into(),
        );
    }
    let tg_id: i32 = tg_id.parse()?;

    let session = Arc::new(SqliteSession::open(&path).await?);
    let SenderPool { runner, handle, .. } = SenderPool::new(session, tg_id);
    let task = tokio::spawn(runner.run());
    let client = Client::with_configuration(
        handle,
        ClientConfiguration {
            retry_policy: Box::new(NoRetries),
            ..Default::default()
        },
    );

    let res: Result<(), Box<dyn std::error::Error>> = async {
        if !client.is_authorized().await? {
            return Err("sessão não autorizada".into());
        }

        let _ = client.iter_dialogs().next().await?;
        let peer = client
            .resolve_username(username)
            .await?
            .ok_or("canal não encontrado")?;
        let r = peer
            .to_ref()
            .await
            .ok_or("referência do canal não encontrada")?;

        let mut sem_midia = 0;
        let mut pulada_por_tamanho = 0;
        let mut ok = 0;
        let mut redirecionada_cdn = 0;
        let mut bytes_baixados = 0;
        let mut outros_erros = Vec::new();
        let mut it = client.iter_messages(r).limit(30);
        while let Some(m) = it.next().await? {
            let Some(media) = m.media() else {
                sem_midia += 1;
                continue;
            };
            if media.size().is_none_or(|size| size > 20_971_520) {
                pulada_por_tamanho += 1;
                continue;
            }

            let mut v = Vec::new();
            match client.download_media_to(&media, &mut v).await {
                Ok(()) => {
                    ok += 1;
                    bytes_baixados += v.len();
                }
                Err(e) => {
                    let erro = e.to_string();
                    if erro.contains("CDN redirect") {
                        redirecionada_cdn += 1;
                    } else {
                        let trecho: String = erro.chars().take(80).collect();
                        if erro.contains("FLOOD") {
                            return Err(trecho.into());
                        }
                        outros_erros.push(trecho);
                    }
                }
            }
        }

        let outro_erro = outros_erros.len();
        let downloads = ok + redirecionada_cdn + outro_erro;
        println!("canal: {canal}");
        println!("sem_midia: {sem_midia}");
        println!("pulada_por_tamanho: {pulada_por_tamanho}");
        println!("ok: {ok}");
        println!("redirecionada_cdn: {redirecionada_cdn}");
        println!("outro_erro: {outro_erro}");
        println!("bytes_baixados: {bytes_baixados}");
        for erro in outros_erros {
            println!("{erro}");
        }
        println!(
            "resultado: {redirecionada_cdn} redirecionamentos para CDN em {downloads} downloads"
        );
        Ok(())
    }
    .await;

    task.abort();
    res
}
