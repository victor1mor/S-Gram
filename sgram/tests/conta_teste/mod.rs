use std::env;
use std::path::PathBuf;
use std::sync::Arc;

use sgram_client::Client;
use sgram_mtsender::SenderPool;
use sgram_session::storages::SqliteSession;
use sgram_session::updates::UpdatesLike;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

#[allow(dead_code)]
pub struct Sessao {
    pub client: Client,
    pub updates: Option<mpsc::UnboundedReceiver<UpdatesLike>>,
    pub runner_handle: JoinHandle<()>,
}

impl Drop for Sessao {
    fn drop(&mut self) {
        self.runner_handle.abort();
    }
}

pub fn verificar_ambiente() {
    let live = env::var("SGRAM_LIVE").unwrap_or_default();
    let tg_id = env::var("TG_ID").unwrap_or_default();
    let conta_a = env::var("SGRAM_CONTA_A").unwrap_or_default();
    let conta_b = env::var("SGRAM_CONTA_B").unwrap_or_default();

    if live != "yes"
        || tg_id.trim().is_empty()
        || conta_a.trim().is_empty()
        || conta_b.trim().is_empty()
    {
        panic!("defina SGRAM_LIVE=yes, TG_ID, SGRAM_CONTA_A e SGRAM_CONTA_B");
    }
}

/// Abre uma sessão JÁ autorizada (SqliteSession). Nunca faz login.
pub async fn abrir(variavel: &str) -> Sessao {
    verificar_ambiente();

    let tg_id_str =
        env::var("TG_ID").expect("defina SGRAM_LIVE=yes, TG_ID, SGRAM_CONTA_A e SGRAM_CONTA_B");
    let tg_id: i32 = tg_id_str
        .trim()
        .trim_matches('"')
        .trim_matches('\'')
        .parse()
        .expect("TG_ID deve ser um inteiro válido");

    let caminho_str =
        env::var(variavel).expect("defina SGRAM_LIVE=yes, TG_ID, SGRAM_CONTA_A e SGRAM_CONTA_B");
    let caminho_limpo = caminho_str.trim().trim_matches('"').trim_matches('\'');
    let path = PathBuf::from(caminho_limpo);

    // 1. Recusar se o caminho for o padrão da CLI (%LOCALAPPDATA%\S-Gram\sgram.session) - essa é a do usuário.
    if path.file_name().and_then(|n| n.to_str()) == Some("sgram.session") {
        panic!("recusado: o caminho aponta para a sessão padrão sgram.session do usuário");
    }

    // 2. SqliteSession::open(caminho); SenderPool::new(sessao, TG_ID); runner numa task;
    //    guardar o handle e o receptor de updates.
    let session = Arc::new(
        SqliteSession::open(&path)
            .await
            .unwrap_or_else(|e| panic!("falha ao abrir sessão sqlite em {path:?}: {e}")),
    );

    let pool = SenderPool::new(session, tg_id);
    let runner_handle = tokio::spawn(pool.runner.run());
    let client = Client::new(pool.handle);

    // 3. is_authorized() falso -> panic sessão não autorizada: rode sgram login (não tenta logar).
    let autorizado = client
        .is_authorized()
        .await
        .expect("falha ao verificar autorização da sessão");

    if !autorizado {
        panic!("sessão não autorizada: rode sgram login");
    }

    // 4. iter_dialogs() uma vez (o stream_updates pede os pares já guardados).
    let _ = client.iter_dialogs().next().await;

    Sessao {
        client,
        updates: Some(pool.updates),
        runner_handle,
    }
}
