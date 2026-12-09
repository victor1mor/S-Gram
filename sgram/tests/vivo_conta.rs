mod conta_teste;

#[tokio::test]
#[ignore = "requer sessão de laboratório já autorizada"]
async fn p01_camada_237() {
    use sgram_client::tl;

    assert_eq!(tl::LAYER, 237);
    let sessao = conta_teste::abrir("SGRAM_CONTA_A").await;
    let tl::enums::Config::Config(config) = sessao
        .client
        .invoke(&tl::functions::help::GetConfig {})
        .await
        .expect("Telegram não retornou help.getConfig");
    assert!(config.this_dc > 0);
    let conta = sessao
        .client
        .get_me()
        .await
        .expect("Telegram não retornou o usuário da sessão");
    assert!(conta.is_self());
    println!("P01: camada 237, help.getConfig e get_me OK");
}

#[tokio::test]
#[ignore = "requer a conta de teste; rode com --include-ignored e SGRAM_LIVE=yes"]
async fn f4_duas_sessoes() {
    conta_teste::verificar_ambiente();

    println!("=== Prova F4: Sessão A (conta de teste) ===");
    let sessao_a = conta_teste::abrir("SGRAM_CONTA_A").await;
    let me_a = sessao_a
        .client
        .get_me()
        .await
        .expect("falha ao obter get_me da sessão A");
    println!("Sessão A OK: id={}", me_a.id());

    println!("=== Prova F4: Sessão B (conta de teste) ===");
    let sessao_b = conta_teste::abrir("SGRAM_CONTA_B").await;
    let me_b = sessao_b
        .client
        .get_me()
        .await
        .expect("falha ao obter get_me da sessão B");
    println!("Sessão B OK: id={}", me_b.id());

    assert_eq!(
        me_a.id(),
        me_b.id(),
        "as duas sessões devem pertencer à mesma conta de teste"
    );

    println!("=== F4: Sessões A e B da conta de teste operando com sucesso na mesma conta! ===");
}

async fn esperar_new_message_exato(
    stream: &mut sgram_client::client::UpdateStream,
    texto_esperado: &str,
    ids_criados: &[i32],
) -> sgram_client::update::Message {
    let timeout_res = tokio::time::timeout(std::time::Duration::from_secs(30), async {
        loop {
            match stream.next().await {
                Ok(sgram_client::update::Update::NewMessage(m)) => {
                    if m.text() == texto_esperado {
                        return m;
                    }
                    // Ignora updates NewMessage com texto diferente
                }
                Ok(_) => {
                    // Ignora qualquer update que não seja NewMessage
                }
                Err(e) => {
                    eprintln!("erro no stream de updates: {e:?}");
                    eprintln!("ids criados para limpeza manual: {ids_criados:?}");
                    panic!("erro no stream ao aguardar '{texto_esperado}': {e:?}");
                }
            }
        }
    })
    .await;

    match timeout_res {
        Ok(m) => m,
        Err(_) => {
            eprintln!("timeout de 30s aguardando mensagem com texto: '{texto_esperado}'");
            eprintln!("ids criados para limpeza manual: {ids_criados:?}");
            panic!("timeout de 30s aguardando '{texto_esperado}'");
        }
    }
}

#[tokio::test]
#[ignore = "requer a conta de teste; rode com --include-ignored e SGRAM_LIVE=yes"]
async fn f5_receber_e_responder() {
    use sgram_client::client::UpdatesConfiguration;
    use sgram_client::message::InputMessage;

    conta_teste::verificar_ambiente();

    println!("=== Prova F5: Abrindo sessões A e B da conta de teste ===");
    let mut a = conta_teste::abrir("SGRAM_CONTA_A").await;
    let mut b = conta_teste::abrir("SGRAM_CONTA_B").await;

    let mut stream_a = a
        .client
        .stream_updates(a.updates.take().unwrap(), UpdatesConfiguration::default())
        .await
        .unwrap();
    let mut stream_b = b
        .client
        .stream_updates(b.updates.take().unwrap(), UpdatesConfiguration::default())
        .await
        .unwrap();

    let salvas = a.client.get_me().await.unwrap().to_ref().await.unwrap();

    let mut ids_totais_para_limpeza = Vec::new();

    for rodada in 1..=3 {
        let marca = format!(
            "{:x}{:x}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            rodada
        );
        println!("--- Rodada {rodada}: marca={marca} ---");

        let texto_ping = format!("sgram-teste ping {marca}");
        let texto_pong = format!("sgram-teste pong {marca}");
        let texto_ping_editado = format!("sgram-teste ping {marca} editado");

        // 1. A manda "sgram-teste ping <marca>". Guarde o id.
        let msg_ping = match a.client.send_message(salvas, texto_ping.clone()).await {
            Ok(m) => m,
            Err(e) => {
                eprintln!("falha no envio do ping: {e:?}");
                eprintln!("ids criados para limpeza manual: {ids_totais_para_limpeza:?}");
                panic!("falha ao enviar ping: {e:?}");
            }
        };
        let id_ping = msg_ping.id();
        ids_totais_para_limpeza.push(id_ping);
        println!("passo 1 ok (id_ping={id_ping})");

        // 2. B espera até 30 s um NewMessage com texto EXATO "sgram-teste ping <marca>".
        //    Guarde essa mensagem recebida (é a "cópia do B").
        let mut copia_b =
            esperar_new_message_exato(&mut stream_b, &texto_ping, &ids_totais_para_limpeza).await;
        println!("passo 2 ok");

        // 3. B responde "sgram-teste pong <marca>" com reply_to = id do ping.
        let msg_pong = match b
            .client
            .send_message(
                salvas,
                InputMessage::new()
                    .text(texto_pong.clone())
                    .reply_to(Some(id_ping)),
            )
            .await
        {
            Ok(m) => m,
            Err(e) => {
                eprintln!("falha no envio do pong: {e:?}");
                eprintln!("ids criados para limpeza manual: {ids_totais_para_limpeza:?}");
                panic!("falha ao enviar pong: {e:?}");
            }
        };
        let id_pong = msg_pong.id();
        ids_totais_para_limpeza.push(id_pong);
        println!("passo 3 ok (id_pong={id_pong})");

        // 4. A espera até 30 s um NewMessage com texto EXATO "sgram-teste pong <marca>";
        //    assert: reply_to_message_id() == Some(id do ping).
        let copia_a_pong =
            esperar_new_message_exato(&mut stream_a, &texto_pong, &ids_totais_para_limpeza).await;
        assert_eq!(
            copia_a_pong.reply_to_message_id(),
            Some(id_ping),
            "reply_to deve apontar para o ping"
        );
        println!("passo 4 ok");

        // 5. A edita o ping para "sgram-teste ping <marca> editado".
        if let Err(e) = a
            .client
            .edit_message(salvas, id_ping, texto_ping_editado.clone())
            .await
        {
            eprintln!("falha ao editar ping: {e:?}");
            eprintln!("ids criados para limpeza manual: {ids_totais_para_limpeza:?}");
            panic!("falha ao editar ping: {e:?}");
        }
        println!("passo 5 ok");

        // 6. B chama refetch() na cópia do B: tem de dar Ok, e a cópia passa a ter
        //    o texto "sgram-teste ping <marca> editado".
        let refetch_ok = copia_b.refetch().await;
        assert!(
            refetch_ok.is_ok(),
            "refetch() da cópia de B deve ser Ok após edição: {refetch_ok:?}"
        );
        assert_eq!(
            copia_b.text(),
            texto_ping_editado,
            "cópia de B deve refletir o texto editado"
        );
        println!("passo 6 ok");

        // 7. A apaga SÓ o ping e o pong (os 2 ids). Mais nada.
        if let Err(e) = a.client.delete_messages(salvas, &[id_ping, id_pong]).await {
            eprintln!("falha ao apagar ping e pong: {e:?}");
            eprintln!("ids criados para limpeza manual: {ids_totais_para_limpeza:?}");
            panic!("falha ao apagar ping e pong: {e:?}");
        }
        println!("passo 7 ok");

        // 8. B chama refetch() de novo na mesma cópia: tem de dar Err (sem panic),
        //    e o texto da cópia continua "sgram-teste ping <marca> editado".
        let refetch_err = copia_b.refetch().await;
        assert!(
            refetch_err.is_err(),
            "refetch() da cópia apagada de B deve retornar Err"
        );
        assert_eq!(
            copia_b.text(),
            texto_ping_editado,
            "cópia de B deve preservar o texto após falha no refetch"
        );
        println!("passo 8 ok");
    }

    println!("=== F5: Todas as 3 rodadas concluidas com sucesso! ===");
}

#[tokio::test]
#[ignore = "requer a conta de teste; rode com --include-ignored e SGRAM_LIVE=yes"]
async fn f6_foto_e_voz() {
    use sgram_client::client::UpdatesConfiguration;
    use sgram_client::media::Attribute;
    use sgram_client::message::InputMessage;
    use sgram_client::tl;

    conta_teste::verificar_ambiente();

    println!("=== Prova F6: Abrindo sessões A e B da conta de teste ===");
    let mut a = conta_teste::abrir("SGRAM_CONTA_A").await;
    let mut b = conta_teste::abrir("SGRAM_CONTA_B").await;

    let _stream_a = a
        .client
        .stream_updates(a.updates.take().unwrap(), UpdatesConfiguration::default())
        .await
        .unwrap();
    let mut stream_b = b
        .client
        .stream_updates(b.updates.take().unwrap(), UpdatesConfiguration::default())
        .await
        .unwrap();

    let salvas = a.client.get_me().await.unwrap().to_ref().await.unwrap();

    let voz = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/voz_1s.ogg");
    let foto = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/foto_64.png");

    let mut ids_criados = Vec::new();

    let marca = format!(
        "{:x}{:x}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        1
    );
    println!("--- F6: marca={marca} ---");

    let legenda_foto = format!("sgram-teste foto {marca}");
    let legenda_voz = format!("sgram-teste voz {marca}");

    // 1. A sobe e manda a foto.
    let up_foto = match a.client.upload_file(foto).await {
        Ok(up) => up,
        Err(e) => {
            eprintln!("falha no upload da foto: {e:?}");
            eprintln!("ids criados para limpeza manual: {ids_criados:?}");
            panic!("falha no upload da foto: {e:?}");
        }
    };
    let input_foto = InputMessage::new()
        .text(legenda_foto.clone())
        .photo(up_foto);
    let msg_foto = match a.client.send_message(salvas, input_foto).await {
        Ok(m) => m,
        Err(e) => {
            eprintln!("falha ao enviar foto: {e:?}");
            eprintln!("ids criados para limpeza manual: {ids_criados:?}");
            panic!("falha ao enviar foto: {e:?}");
        }
    };
    let id_foto = msg_foto.id();
    ids_criados.push(id_foto);
    println!("passo 1 ok (id_foto={id_foto})");

    // 2. B recebe; a mídia é Photo.
    let copia_b_foto = esperar_new_message_exato(&mut stream_b, &legenda_foto, &ids_criados).await;
    if !matches!(
        copia_b_foto.media(),
        Some(sgram_client::media::Media::Photo(_))
    ) {
        eprintln!("ids criados para limpeza manual: {ids_criados:?}");
        panic!("esperava midia Photo na mensagem da foto");
    }
    println!("passo 2 ok (midia=Photo)");

    // 3. A sobe e manda a voz.
    let up_voz = match a.client.upload_file(voz).await {
        Ok(up) => up,
        Err(e) => {
            eprintln!("falha no upload da voz: {e:?}");
            eprintln!("ids criados para limpeza manual: {ids_criados:?}");
            panic!("falha no upload da voz: {e:?}");
        }
    };
    let input_voz = InputMessage::new()
        .text(legenda_voz.clone())
        .document(up_voz)
        .mime_type("audio/ogg")
        .attribute(Attribute::Voice {
            duration: std::time::Duration::from_secs(1),
            waveform: None,
        });
    let msg_voz = match a.client.send_message(salvas, input_voz).await {
        Ok(m) => m,
        Err(e) => {
            eprintln!("falha ao enviar voz: {e:?}");
            eprintln!("ids criados para limpeza manual: {ids_criados:?}");
            panic!("falha ao enviar voz: {e:?}");
        }
    };
    let id_voz = msg_voz.id();
    ids_criados.push(id_voz);
    println!("passo 3 ok (id_voz={id_voz})");

    // 4. B recebe; é Document com atributo de voz e duração >= 1.
    let copia_b_voz = esperar_new_message_exato(&mut stream_b, &legenda_voz, &ids_criados).await;
    let Some(sgram_client::media::Media::Document(doc)) = copia_b_voz.media() else {
        eprintln!("ids criados para limpeza manual: {ids_criados:?}");
        panic!("esperava midia Document na mensagem de voz");
    };

    let Some(tl::enums::Document::Document(ref d)) = doc.raw.document else {
        eprintln!("ids criados para limpeza manual: {ids_criados:?}");
        panic!("esperava raw.document como tl::enums::Document::Document");
    };

    let eh_voz = d
        .attributes
        .iter()
        .any(|attr| matches!(attr, tl::enums::DocumentAttribute::Audio(x) if x.voice));
    if !eh_voz {
        eprintln!("ids criados para limpeza manual: {ids_criados:?}");
        panic!("documento deve ter atributo DocumentAttribute::Audio com voice == true");
    }

    let duracao = doc.duration();
    if duracao.is_none() || duracao.unwrap() < 1.0 {
        eprintln!("ids criados para limpeza manual: {ids_criados:?}");
        panic!("duração da voz deve ser >= 1.0, obteve: {duracao:?}");
    }
    println!("passo 4 ok (midia=Document[Voice], duracao={duracao:?})");

    // 5. B baixa a voz; igual byte a byte ao arquivo. Imprima o tamanho em bytes.
    let mut baixado: Vec<u8> = Vec::new();
    if let Err(e) = b.client.download_media_to(&doc, &mut baixado).await {
        eprintln!("falha no download da voz: {e:?}");
        eprintln!("ids criados para limpeza manual: {ids_criados:?}");
        panic!("falha no download da voz: {e:?}");
    }
    let esperado = std::fs::read(voz).expect("falha ao ler fixture de voz");
    if baixado != esperado {
        eprintln!("ids criados para limpeza manual: {ids_criados:?}");
        panic!("arquivo baixado difere byte a byte da fixture");
    }
    println!("passo 5 ok (tamanho_baixado={} bytes)", baixado.len());

    // 6. A apaga SÓ as 2 mensagens criadas.
    if let Err(e) = a.client.delete_messages(salvas, &[id_foto, id_voz]).await {
        eprintln!("falha ao apagar mensagens: {e:?}");
        eprintln!("ids criados para limpeza manual: {ids_criados:?}");
        panic!("falha ao apagar mensagens: {e:?}");
    }
    println!("passo 6 ok (mensagens apagadas: {ids_criados:?})");

    println!("=== F6: Prova de foto e voz concluída com sucesso! ===");
}

#[tokio::test]
#[ignore = "requer a conta de teste; rode com --include-ignored e SGRAM_LIVE=yes"]
async fn f8_canal_e_grupo() {
    use sgram_client::message::InputMessage;

    conta_teste::verificar_ambiente();

    println!("=== Prova F8: Abrindo sessões A e B da conta de teste ===");
    let a = conta_teste::abrir("SGRAM_CONTA_A").await;
    let b = conta_teste::abrir("SGRAM_CONTA_B").await;

    let voz = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("voz_1s.ogg");
    let esperado = std::fs::read(&voz).expect("falha ao ler fixture de voz");

    let alvos = [("TESTE01SGRAM", "canal"), ("TESTE02SGRAM", "grupo")];

    for (nome, tipo) in alvos {
        let marca = format!(
            "{:x}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        println!("alvo: @{nome} ({tipo})");
        println!("marca: {marca}");

        let mut ids_criados = Vec::new();

        // a) A resolve o alvo e obtém to_ref()
        let alvo_a = a
            .client
            .resolve_username(nome)
            .await
            .expect("A falhou ao resolver username")
            .unwrap_or_else(|| panic!("alvo @{nome} não encontrado para A"));
        let r_a = alvo_a.to_ref().await.expect("A falhou ao obter to_ref()");

        // b) A sobe voz_1s.ogg e manda como documento
        let up_voz = match a.client.upload_file(&voz).await {
            Ok(up) => up,
            Err(e) => {
                eprintln!("falha no upload da voz: {e:?}");
                panic!("falha no upload da voz: {e:?}");
            }
        };
        let legenda = format!("sgram-teste {tipo} {marca}");
        let input_voz = InputMessage::new()
            .text(legenda)
            .document(up_voz)
            .mime_type("audio/ogg");

        let msg_a = match a.client.send_message(r_a, input_voz).await {
            Ok(m) => m,
            Err(e) => {
                eprintln!("falha ao enviar documento no {tipo} @{nome}: {e:?}");
                panic!("falha ao enviar documento: {e:?}");
            }
        };
        let id = msg_a.id();
        ids_criados.push(id);
        println!("id criado: {id}");
        println!("passo ok");

        // c) B resolve o mesmo nome e lê com iter_messages(r_b).limit(20)
        let alvo_b = b
            .client
            .resolve_username(nome)
            .await
            .expect("B falhou ao resolver username")
            .unwrap_or_else(|| panic!("alvo @{nome} não encontrado para B"));
        let r_b = alvo_b.to_ref().await.expect("B falhou ao obter to_ref()");

        let mut it = b.client.iter_messages(r_b).limit(20);
        let mut msg_encontrada = None;
        while let Some(m) = it.next().await.expect("B falhou ao iterar mensagens") {
            if m.id() == id {
                msg_encontrada = Some(m);
                break;
            }
        }
        let mut msg = msg_encontrada.unwrap_or_else(|| {
            eprintln!("ids criados para limpeza manual: {ids_criados:?}");
            panic!("mensagem {id} não encontrada por B no {tipo} @{nome}");
        });
        println!("passo ok");

        // d) B baixa com download_message_media_to(&mut msg, &mut baixado)
        let mut baixado = Vec::new();
        if let Err(e) = b
            .client
            .download_message_media_to(&mut msg, &mut baixado)
            .await
        {
            eprintln!("ids criados para limpeza manual: {ids_criados:?}");
            panic!("falha no download_message_media_to: {e:?}");
        }
        assert_eq!(
            baixado, esperado,
            "arquivo baixado difere byte a byte da fixture"
        );
        println!("tamanho: {} bytes", baixado.len());
        println!("passo ok");

        // e) A apaga SÓ a mensagem criada
        if let Err(e) = a.client.delete_messages(r_a, &[id]).await {
            eprintln!("ids criados para limpeza manual: {ids_criados:?}");
            panic!("falha ao apagar mensagem criada {id}: {e:?}");
        }
        println!("passo ok");
    }

    println!("=== F8: Prova de canal e grupo concluída com sucesso! ===");
}

#[tokio::test]
#[ignore = "requer a conta de teste; rode com --include-ignored e SGRAM_LIVE=yes"]
async fn g1_retomar() {
    use sgram_client::client::UpdatesConfiguration;
    use sgram_client::message::InputMessage;

    conta_teste::verificar_ambiente();

    let a = conta_teste::abrir("SGRAM_CONTA_A").await;
    let mut b = conta_teste::abrir("SGRAM_CONTA_B").await;

    let mut stream_b = b
        .client
        .stream_updates(b.updates.take().unwrap(), UpdatesConfiguration::default())
        .await
        .unwrap();

    let salvas = a.client.get_me().await.unwrap().to_ref().await.unwrap();

    let mut ids_criados = Vec::new();

    let original: Vec<u8> = (0..1_572_864usize)
        .map(|i| (i.wrapping_mul(31) % 251) as u8)
        .collect();

    let marca = format!(
        "{:x}{:x}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        1
    );
    println!("marca: {marca}");

    let legenda = format!("sgram-teste retomar {marca}");

    let up = match a
        .client
        .upload_stream(
            &mut original.as_slice(),
            original.len(),
            "sgram-teste-retomar.bin".to_string(),
        )
        .await
    {
        Ok(u) => u,
        Err(e) => {
            eprintln!("falha no upload_stream: {e:?}");
            panic!("falha no upload_stream: {e:?}");
        }
    };

    let input = InputMessage::new()
        .text(legenda.clone())
        .document(up)
        .mime_type("application/octet-stream");

    let msg_a = match a.client.send_message(salvas, input).await {
        Ok(m) => m,
        Err(e) => {
            eprintln!("falha ao enviar mensagem: {e:?}");
            panic!("falha ao enviar mensagem: {e:?}");
        }
    };
    let id = msg_a.id();
    ids_criados.push(id);
    println!("id criado: {id}");

    let copia_b = esperar_new_message_exato(&mut stream_b, &legenda, &ids_criados).await;
    let mut copia = copia_b;

    for offset in [0u64, 524_288, 1_048_576] {
        let mut parte: Vec<u8> = Vec::new();
        let n = match b
            .client
            .download_message_media_from(&mut copia, offset, &mut parte)
            .await
        {
            Ok(n) => n,
            Err(e) => {
                eprintln!("ids criados para limpeza manual: {ids_criados:?}");
                panic!("falha no download_message_media_from offset {offset}: {e:?}");
            }
        };
        assert_eq!(n as usize, original.len() - offset as usize);
        assert_eq!(parte, original[offset as usize..]);
        println!("offset {offset} ok ({n} bytes)");
    }

    let mut lixo: Vec<u8> = Vec::new();
    match b
        .client
        .download_message_media_from(&mut copia, 1000, &mut lixo)
        .await
    {
        Err(e) if e.kind() == std::io::ErrorKind::InvalidInput => {
            println!("offset 1000 recusado ok");
        }
        other => {
            eprintln!("ids criados para limpeza manual: {ids_criados:?}");
            panic!("esperava erro InvalidInput para offset 1000, obteve: {other:?}");
        }
    }

    if let Err(e) = a.client.delete_messages(salvas, &[id]).await {
        eprintln!("ids criados para limpeza manual: {ids_criados:?}");
        panic!("falha ao apagar mensagem criada {id}: {e:?}");
    }

    println!("ok");
}
