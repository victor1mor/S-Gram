# Paridade funcional do S-Gram com o Telegram

Referência levantada em 09/12/2026. Esta matriz fixa a referência técnica inicial.
A camada 237 do Telegram Desktop 7.5.2 foi confirmada como alvo da P01 em 09/12/2026.

## Referências

| Superfície | Referência fixada | Condição da prova |
| --- | --- | --- |
| API documentada | [Camada 225](https://core.telegram.org/api/layers) e [esquema JSON](https://core.telegram.org/schema/json) | SHA-256 do JSON observado `41184a3013dc6494beced0b5e033fa5bf43a149047dca362b9af51606254f46e` |
| Telegram Desktop para Windows, macOS e Linux | [7.5.2](https://github.com/telegramdesktop/tdesktop/releases/tag/v7.5.2), revisão `1044202c31df95c49a2773fddca6ddb8797b0048` | [TL do código publicado](https://github.com/telegramdesktop/tdesktop/blob/1044202c31df95c49a2773fddca6ddb8797b0048/Telegram/SourceFiles/mtproto/scheme/api.tl), camada 237, SHA-256 `8d4e3e6ff6ab3c1ff76673d61b8c8d7070d99b62400c0d72a3954a742cdcdf63` |
| Android | [Fonte 13.4.6, build 7421](https://github.com/TelegramMessenger/Telegram-Android/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/gradle.properties), revisão `4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7` | [TLRPC](https://github.com/TelegramMessenger/Telegram-Android/blob/4a0740dc2a41e53bbb563eee9dafdcf3999bb8d7/TMessagesProj/src/main/java/org/telegram/tgnet/TLRPC.java) declara 237. Registrar versão instalada e canal de distribuição quando houver prova |
| iPhone e iPad | [Telegram Messenger 13.5](https://apps.apple.com/br/app/telegram-messenger/id686449807). Fonte observada em `4334a025cfdfcbf10ed5d98d5f07914797e7c19f` | A identidade do binário é a da App Store. A revisão de código observada não foi vinculada ao binário |
| macOS nativo | [13.5.0](https://telegram.org/macos). Fonte observada em `048f6f11c77675b0ebc8a3137f4b8d9e4f2da2e7` | Testar à parte do Telegram Desktop. A revisão de código observada não foi vinculada ao binário |
| WebA | [Aplicativo oficial](https://web.telegram.org/a/), entrada observada `assets/index-rWKIZn0L.js` | Fonte observada em `96f6294763b298709e38d83ddd02874a89fff730`. Registrar a entrada e o navegador na prova |
| WebK | [Aplicativo oficial](https://web.telegram.org/k/), entrada observada `index-Dthh6gB6.js` | Fonte observada em `9d427e76a688569596e495ab43873bf05513c45e`. Registrar a entrada e o navegador na prova |
| S-Gram | [Release pública v1.2.0](https://github.com/victor1mor/S-Gram/releases/tag/v1.2.0), revisão `aab1aa1394a5384301c48aa2b19e3518666bf8a5` | [api.tl](../sgram-tl-types/tl/api.tl), camada 222 |

A versão atual do portal de documentação e a versão publicada no código dos clientes oficiais
divergem. A P01 tem como alvo técnico a camada 237 do Telegram Desktop 7.5.2, confirmada
também no código Android observado. A camada 225 continua como referência de
documentação. A atualização deverá demonstrar que o servidor aceita o handshake do S-Gram, com
a identidade do próprio aplicativo.

| Alvo TL | Métodos no alvo | Mesmo nome e ID | ID alterado | Só no alvo | Construtores no alvo | Mesmo nome e ID | ID alterado | Só no alvo |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Documentação 225 | 783 | 742 | 10 | 31 | 1.573 | 1.512 | 28 | 33 |
| Telegram Desktop 237 | 913 | 729 | 23 | 161 | 1.793 | 1.462 | 61 | 270 |

O S-Gram local tem 754 métodos e 1.541 construtores da API. O comparador usa nome e ID de
32 bits. A presença de uma definição TL estabelece cobertura do esquema. O suporte funcional
exige prova pelo ponto de entrada entregue. Três itens específicos da referência nova são
comunidades, mensagens efêmeras e feed. Definições de Wallet e TON ficam na matriz como
disponibilidade a verificar por cliente, conta e região, sem inferir acesso pelo esquema.
[Esquema da camada 237](https://raw.githubusercontent.com/telegramdesktop/tdesktop/1044202c31df95c49a2773fddca6ddb8797b0048/Telegram/SourceFiles/mtproto/scheme/api.tl) · [Novidades oficiais](https://telegram.org/blog)

## Como registrar a prova

- Cada linha tem um ID estável, uma fatia responsável e um resultado verificável. Uma linha
  com várias operações só fecha quando toda operação aplicável tiver evidência. Expanda a
  linha em casos individuais da mesma fatia quando a plataforma, permissão ou resultado variar.
- Nas linhas com **cliente que oferece**, confirme o comportamento na versão de referência
  antes de atribuir a aplicabilidade. Anote o cliente, a versão, a plataforma, o tipo de conta,
  a permissão e o resultado. Uma ausência em uma plataforma não elimina a exigência onde o
  aplicativo de referência oferece o fluxo. Preserve prova da ausência se usada na conclusão.
- Para motor, use o ponto de entrada real do S-Gram e um cliente oficial como contraparte.
  Para jornadas de aplicativo, use também a interface e a plataforma dessa jornada.
- **Histórico** remete à prova da v1.2.0 e precisa de reconfirmação no candidato final. **Aberto**
  inclui código sem prova suficiente. **Externo** indica uma restrição confirmada do serviço.
  **A verificar** indica que o TL ou material público aponta para o recurso e que a
  disponibilidade ainda precisa ser confirmada. Só conte como aprovado com a prova exigida.
- As provas ao vivo usam contas de laboratório dedicadas. Dois dispositivos da mesma conta servem para sincronização.
  Interoperação entre pessoas, perfis de admin e chamadas requerem contas de laboratório distintas
  devidamente autorizadas. Operações reais de cobrança ou transferência de valor exigem autorização
  específica antes da execução. Os casos de produto com conta ou região restrita permanecem no
  inventário até a restrição ser demonstrada.
- O alvo é a experiência de cliente na rede Telegram. Bot API HTTP e serviços associados servem de
  contraparte quando integram uma jornada. Wallet, lojas, provedores de pagamento e serviços do
  Telegram continuam com suas identidades e permissões próprias. São referências de
  comportamento a [FAQ](https://telegram.org/faq),
  o [catálogo da API](https://core.telegram.org/), o [blog de lançamentos](https://telegram.org/blog)
  e a [lista de aplicativos oficiais](https://telegram.org/apps).

## Inventário verificável

As referências Android, iOS, Desktop, macOS nativo, WebA e WebK formam a matriz de plataformas.
A coluna de contexto especifica onde provar a operação. As linhas de plataforma da P22 incluem
as extensões de relógio divulgadas para iOS e Android quando a versão de referência as oferecer.

| ID | Fluxo | Contas, plataformas ou pré-condição | Resultado esperado | Estado na v1.2.0 |
| --- | --- | --- | --- | --- |
| P01.01 | Esquema, gerador e negociação de camada | Cliente próprio e referências TL | Comparador por nome e ID, serialização dos tipos afetados e handshake aceito | Aberto |
| P01.02 | Contratos estáveis de Rust e CLI | Consumidor Rust externo e binário | Consumidor fixado compila ou recebe migração explícita. Operações públicas existentes mantêm o comportamento documentado | Aberto |
| P02.01 | Transporte e proxies | IPv4, IPv6 e proxies ofertados pela referência | Conectar nos cenários suportados e recuperar falha transitória sem duplicar envio | Aberto |
| P02.02 | Migração de DC, timeouts e espera | Conta de laboratório e rede controlada | Continuar no DC indicado, respeitar espera e devolver resultado determinístico | Aberto |
| P03.01 | Telefone, código, cadastro, 2FA e recuperação | Conta de laboratório, canais habilitados | Entrar em sessão nova e validar código expirado, senha incorreta e recuperação aplicável | Aberto |
| P03.02 | QR, confirmação e migração no login | Sessão nova e cliente autorizado | Renovar QR e concluir autorização, inclusive quando o servidor indicar migração | Aberto |
| P03.03 | Dispositivos, sessões, logout e várias contas | Dois dispositivos e duas contas de teste | Persistir, alternar e revogar a sessão correta. Dados de outra conta permanecem isolados | Histórico parcial F4 |
| P03.04 | Passkeys | Cliente de terceiros | Respeitar o bloqueio documentado e registrar diferença visível no resultado | Externo |
| P03.05 | Login pago, por e-mail, verificação Firebase ou SIM | Dispositivo, conta e região elegíveis | Confirmar no cliente de referência quais modalidades existem e provar conclusão ou recusa do servidor com a identidade própria | A verificar |
| P04.01 | Recebimento e eventos de mensagem | Duas sessões | Receber texto, edição, exclusão, digitação, leitura e presença na ordem necessária ao estado final | Histórico parcial F5 |
| P04.02 | Lacunas, estado persistido, reconexão e pressão na fila | Conta, canal e sessões concorrentes | Recuperar diferença após reinício e reconciliar todos os eventos exigidos sem perda silenciosa | Aberto |
| P05.01 | Texto, resposta, citações e edição | Duas contas | Mensagem e referência aparecem nos dois sentidos. Edição e nova leitura concordam | Histórico F5/F7 |
| P05.02 | Exclusão, encaminhamento, fixação e leitura | Privado, grupo, canal e permissões aplicáveis | O estado nos dois clientes reflete a operação e a política de compartilhamento | Aberto |
| P05.03 | Presença, digitação, proteção de conteúdo e expiração | Conversa e regra compatíveis | Estado e prazo são respeitados pelos dois clientes | Aberto |
| P06.01 | Busca por conversa, global e posts públicos | Conta comum, chats e canais conhecidos | Busca encontra os itens previstos com filtros, paginação e resultados patrocinados quando aplicáveis | Aberto |
| P06.02 | Arquivo, pastas compartilháveis, rascunhos e Salvas | Duas sessões | Pastas, convites, alterações, arquivo e rascunhos sincronizam e reabrem corretamente | Aberto |
| P06.03 | Contatos, perfil, notas, música e visibilidade | Dono e visitante | Edições autorizadas sincronizam. Bloqueio e visibilidade são confirmados externamente | Aberto |
| P06.04 | Exportação e edição da conta | Dono da conta, cliente que oferece | Exportar o recorte escolhido com conteúdo e mídia íntegros. Confirmar efeitos das mudanças de conta | Aberto |
| P07.01 | Criar, entrar, sair e administrar grupo ou canal | Dono, admin, membro e visitante | Resolver envio, convites e pedidos de entrada para cada papel | Aberto |
| P07.02 | Cargos, etiquetas, transferência, permissão e moderação | Dono, admin com e sem direitos, membro | Ações permitidas funcionam e recusa preserva direitos e estado | Aberto |
| P07.03 | Registro administrativo, estatísticas e patrocinados | Canal elegível e administração de laboratório | Registro, contadores e eventos de exibição correspondem ao cliente de referência | Aberto |
| P07.04 | Comunidades, vínculo e pedidos de aprovação | Grupos, canais e bots, cliente que oferece | Criar ou abrir a comunidade e conferir vínculos, entrada e moderação com cada papel | A verificar |
| P07.05 | Mensagens de boas-vindas e automação de moderação | Admin, bot e membro novo | Mensagem chega só ao público configurado. Aprovação e moderação aparecem para o admin | Aberto |
| P08.01 | Tópicos e histórico por tópico | Fórum e papéis autorizados | Criar, editar e fechar. Conferir paginação, envio, respostas e leitura no tópico correto | Aberto |
| P08.02 | Comentários de canal e mensagens diretas | Canal com discussão e caixa direta configuradas | Encadear resposta, notificar e reabrir a discussão ou caixa correta | Aberto |
| P08.03 | Propostas de postagem, inclusive condicionais | Proponente e admin de canal | Propor, editar, aprovar e registrar entrega com o estado correto | Aberto |
| P09.01 | Texto rico, documentos inline, botões, efeitos e reações | Cliente que oferece, usuário e bot quando permitido | Formatação e interação equivalentes nos dois sentidos. Reação atualiza nos dois clientes | Aberto |
| P09.02 | Enquetes, quizzes, votos e checklists | Autor, votante e admin | Criar, votar, editar quando permitido e reconciliar resultados e conclusão de itens | Aberto |
| P09.03 | Agendamento, envio silencioso e recorrência | Conta que pode agendar | Entrega, recorrência e cancelamento correspondem à programação conferida no oficial | Aberto |
| P09.04 | Mensagens efêmeras e interações temporárias | Grupo e papéis elegíveis | Enviar, exibir, interagir e expirar com a visibilidade definida pelo serviço | A verificar |
| P10.01 | Fotos, voz, documentos e álbuns | Privado, grupo e canal | Tipo e metadados corretos. Documento e voz baixados preservam bytes quando aplicável | Histórico parcial F6/F8 |
| P10.02 | Vídeo, GIF, foto com movimento, stickers e localização | Cliente que oferece, conta comum e Premium | Envio, recebimento e atualização coerentes em cada formato | Aberto |
| P10.03 | Arquivos grandes, limites e interrupção de upload | Conta normal e Premium | Aceitar o tamanho permitido, recusar excesso e conferir o arquivo recebido por hash | Aberto |
| P11.01 | Download por biblioteca e CLI | Arquivo em privado, grupo e canal | Arquivo completo com mesmo hash e sem sobrescrever destino existente | Histórico parcial F8 |
| P11.02 | Retomada e renovação de referência | Transferência interrompida e documento expirado | Retomar no offset devido. Capturar referência vencida real e confirmar recuperação do mesmo arquivo | Histórico G1, renovação simulada em G2 |
| P12.01 | CDN, integridade e leitura por intervalo | Mídia que redirecione no Telegram | Capturar o redirecionamento real e concluir com hash idêntico. Rejeitar bloco inválido no teste controlado | Aberto |
| P13.01 | Chat secreto, chave e estado do dispositivo | Duas contas e aparelho adicional | Criar e aceitar nos dois sentidos, verificar chaves e restringir o estado ao dispositivo participante | Aberto |
| P13.02 | Texto, mídia, expiração e troca de chave secreta | Chat secreto em uso | Mensagem e mídia chegam, expiração ocorre e troca de chave preserva a sessão válida | Aberto |
| P14.01 | Chamada individual de voz e vídeo | Duas contas em clientes distintos | Iniciar, atender, confirmar chaves, carregar mídia nos dois sentidos e encerrar | Aberto |
| P14.02 | Dispositivos, compartilhamento e perda de rede | Cliente que oferece, rede controlada | Trocar dispositivo e compartilhar quando suportado. Recuperar ou desligar coerentemente depois da queda | Aberto |
| P15.01 | Conferência e chat de voz ou vídeo | S-Gram e dois clientes oficiais | Entrar, sair, publicar e receber mídia, com papéis e compartilhamento coerentes | Aberto |
| P15.02 | Comentários, reações, convites e gravação de chamada | Organizador e participante autorizados | Eventos e permissões correspondem ao app oficial, inclusive na reentrada | Aberto |
| P16.01 | Transmissão ao vivo, RTMP quando aplicável e audiência | Organizador autorizado, espectador e cliente que oferece | Iniciar, reproduzir, retomar após queda e encerrar com estado sincronizado | Aberto |
| P17.01 | Publicar, editar, visualizar e restringir Stories | Usuário, canal e contas elegíveis ou excluídas | Visibilidade e edição corretas nos dois sentidos | Aberto |
| P17.02 | Álbum, arquivo, destaque, repost, reação e Story ao vivo | Cliente que oferece, conta elegível | Estado, percurso de acesso e interações equivalentes | Aberto |
| P18.01 | Token, comandos, inline, callbacks e texto rico de bot | Bot de laboratório com conta comum | Enviar e responder nos dois sentidos, conferir escopo e eventos | Aberto |
| P18.02 | Bots convidados, gerenciados, widgets e bot a bot | Bot habilitado, grupo e privado | Interação fica dentro da permissão concedida. Estado e callback chegam à contraparte esperada | Aberto |
| P19.01 | Perfil Business, saudação, ausência e atalhos | Conta elegível, contato externo | Horário, critérios e respostas aparecem conforme configurados | Aberto |
| P19.02 | Bot conectado, escopo e revogação | Conta Business e bot | Enviar em nome da conta dentro da autorização e confirmar efeito imediato da revogação | Aberto |
| P20.01 | Premium, limites, boosts e sorteios | Conta comum, Premium e canal elegível | Recursos e limites aparecem conforme conta e resultados sincronizam | Aberto |
| P20.02 | Stars, presentes e assinaturas | Conta e região elegíveis, valor autorizado quando necessário | Saldo e transação seguem os estados de cobrança, entrega e estorno da referência | Aberto |
| P20.03 | Mídia paga, oferta, leilões e colecionáveis | Anfitrião, comprador e conta excluída do acesso | Provar permissão, confirmação e acesso pós-pagamento em ambiente autorizado | Aberto |
| P20.04 | Tradução, transcrição, resumos e composição | Cliente, idioma e conta elegíveis | Respeitar disponibilidade, consentimento, seleção e cancelamento. Comparar o fluxo oferecido pelo Telegram | Aberto |
| P20.05 | Wallet, TON e integrações associadas | Cliente, conta e região onde a interface estiver disponibilizada | Identificar os fluxos efetivamente oferecidos e provar abertura, autenticação e estados com as permissões oficiais | A verificar |
| P21.01 | Interface, acessibilidade, aparência e idioma | Plataformas de referência | Executar jornadas com teclado e leitor de tela nas plataformas aplicáveis, incluindo estados intermediários e erros | Aberto |
| P21.02 | Composer, reprodução, edição, cache e galeria | Android, iOS, Desktop, macOS nativo e Web onde aplicável | Abrir e editar mídia, exercer atalhos e controlar cache, mantendo a coerência com o motor | Aberto |
| P21.03 | Feed, recomendações, filtros e conteúdo patrocinado | Cliente que oferece, conta elegível | Reproduzir leitura, ocultação, preferências, estados de interação e confirmação de visualização aplicáveis | A verificar |
| P22.01 | Push, segundo plano, atalhos e compartilhamento | Aparelhos e navegador nas plataformas que oferecem | Receber com app fechado, abrir conversa correta e conservar estado após suspensão e reinício | Aberto |
| P22.02 | Deep links, integração de sistema e múltiplos perfis | Instalação limpa e links válidos e inválidos | Resolver caminho e conta correta e respeitar confirmação do sistema quando exigida | Aberto |
| P22.03 | Relógios, tablet e integração móvel específica | iPad, watchOS e Wear OS nos clientes que oferecem | Provar as jornadas divulgadas do dispositivo, com registro de plataforma e versão | A verificar |
| P23.01 | Abrir, autorizar e encerrar Mini Apps | Mini App e bot de laboratório | Abrir por chat e link, aceitar ou recusar permissão, devolver resultado e encerrar | Aberto |
| P23.02 | Navegador interno, Instant View, jogos e integrações web | Cliente que oferece | Abrir os destinos e fluxos suportados, respeitar permissões, sessão e retorno ao chat | Aberto |
| P24.01 | Aceitação do motor, CLI e aplicativos | Todas as plataformas e contas da matriz | Ficha por caso aplicável, com função, versão, resultado, evidência e bloqueio quando houver | Aberto |
| P24.02 | Revisão de mudanças e decisão da versão | Baseline fixada e referências atualizadas | Revisar diferenças surgidas desde a P00, fechar os casos necessários e entregar resultado por plataforma | Aberto |

## Fila de execução e prova de fechamento

| Fatia | Escopo | Prova para fechar |
| --- | --- | --- |
| P00 | Fixar referências, inventário e critérios | Referências verificáveis, inventário íntegro e aceite do alvo revisto pelo mantenedor |
| P01 | Camada e contratos | Comparação automática com TL fixado, serialização e handshake real. Revalidar os consumidores Rust e CLI |
| P02 | Rede e DCs | Interromper ao vivo leitura e envio. Provar reconexão, migração, proxy e ausência de duplicata |
| P03 | Acesso e dispositivos | Repetir login disponível, QR, reinício, revogação e isolamento de contas. Registrar passkeys e outras restrições separadamente |
| P04 | Sincronização | Gerar volume acima da fila padrão com uma sessão offline. Reiniciar e reconciliar o estado final nos dois clientes |
| P05 | Mensagens | Troca nos dois sentidos e comparação de histórico, referências e estado depois das mutações |
| P06 | Conta, organização e busca | Criar e alterar em ambos os clientes. Verificar visibilidade e bloqueio de fora da conta |
| P07 | Grupos, canais e comunidades | Testar dono, admin e membro. Confirmar moderação, permissões, rejeições e estado propagado |
| P08 | Fóruns e discussões | Publicar em tópico e comentário e encaminhar proposta ou DM ao destino correto |
| P09 | Recursos de mensagem | Interoperar em cada formato e conferir resultados, expiração e entrega agendada |
| P10 | Upload e mídia | Ver tipos e metadados no oficial, comparar bytes e provar limites das contas habilitadas |
| P11 | Downloads e referências | Retomar pela CLI com hash igual e registrar recuperação de expiração real do Telegram |
| P12 | CDN | Redirecionamento real, hash correto e verificação de integridade com caso negativo controlado |
| P13 | Chats secretos | Interoperar com app oficial, verificar chave, expiração e isolamento por dispositivo |
| P14 | Chamadas individuais | Fazer e receber chamada com áudio e vídeo úteis, testar chave, queda e encerramento |
| P15 | Chamadas em grupo | Operar com dois clientes oficiais e S-Gram. Validar mídias, papéis e compartilhamento |
| P16 | Lives | Transmitir e reproduzir, testar entrada tardia e registrar sincronização de encerramento |
| P17 | Stories | Publicar e consumir em ambos os sentidos. Comprovar visibilidade com conta excluída |
| P18 | Bots | Fazer o bot concluir cada jornada aplicável em privado, grupo e canal |
| P19 | Business | Confirmar disparos, identidade em uso, permissões e revogação com contato externo de teste |
| P20 | Recursos condicionados de conta | Confirmar elegibilidade, indisponibilidade e percursos acessíveis. Cobrança e estorno só em laboratório autorizado |
| P21 | Aplicativo | Executar jornadas por plataforma com acessibilidade, mídia, cache e tratamento de erros |
| P22 | Integrações de plataforma | Validar push com app fechado, links, compartilhamento, extensões e recuperação de sessão |
| P23 | Mini Apps e web | Aplicação de laboratório abre por chat e link, pede permissão, conclui e retorna ao Telegram |
| P24 | Aceitação | Reexecutar os casos aplicáveis, revisar a referência e discriminar qualquer bloqueio externo na decisão |

### P01 — Contrato da camada 237

O esquema preserva os nomes, identificadores, parâmetros e tipos de retorno do [TL fixado
do Telegram Desktop 7.5.2](https://raw.githubusercontent.com/telegramdesktop/tdesktop/1044202c31df95c49a2773fddca6ddb8797b0048/Telegram/SourceFiles/mtproto/scheme/api.tl).
O gerador usa o namespace do tipo retornado para emitir o enum. Há construtores na raiz
para tipos com namespace, como `wallet.StakingPrepared`.

- Os builders `Button`, `Key` e `ReplyMarkup` mantêm suas assinaturas. Consumidores do
  campo `Button::raw` devem usar `KeyboardInlineButton`, com o comportamento em
  `InlineButtonType`. As linhas de markup inline passaram a `KeyboardInlineButtonRow`.
- Os métodos de alto nível `join_chat` e `accept_invite_link` continuam retornando
  `Result<Option<Peer>, InvocationError>`. Consumidores de TL bruto recebem
  `messages.ChatInviteJoinResult` e devem tratar `Ok` e `WebView`. O alto nível
  sinaliza que a verificação WebView é necessária.
- Os consumidores de enums TL brutos devem considerar os novos construtores e o
  `Box` dos tipos de enquete recursivos. `Media` e `Poll` preservam as assinaturas
  dos acessores existentes. Comunidades mantêm o objeto bruto no wrapper `Group`.
  Os fluxos específicos de comunidades pertencem à P07.

- As datas públicas seguem como na v2.0.0 (`jiff::Timestamp`). A P01 original trocava
  `chrono` por `time`; na reaplicação essa parte ficou de fora, porque a v2.0.0 já tinha
  retirado o `chrono`. Os snapshots de sessão também seguem com `serde_with`, como na v2.0.0.

Para o handshake ao vivo, use sessões de laboratório já autorizadas e a identidade própria
do S-Gram. Configure as variáveis no mesmo terminal. Use o API ID numérico do aplicativo
com que as sessões foram criadas.

```powershell
& {
    $env:SGRAM_LIVE = 'yes'
    $env:TG_ID = Read-Host 'API ID numérico do aplicativo S-Gram'
    $env:SGRAM_CONTA_A = '<caminho da sessão A>'
    $env:SGRAM_CONTA_B = '<caminho da sessão B>'
    if ($env:TG_ID -notmatch '^[1-9][0-9]*$') { throw 'Informe o API ID numérico do aplicativo.' }
    if (-not (Test-Path -LiteralPath $env:SGRAM_CONTA_A -PathType Leaf) -or
        -not (Test-Path -LiteralPath $env:SGRAM_CONTA_B -PathType Leaf)) {
        throw 'As sessões de laboratório não estão nesses caminhos.'
    }
    cargo test -p sgram --test vivo_conta --locked p01_camada_237 -- --ignored --exact --nocapture
}
```

A prova valida a constante de camada, uma resposta do Telegram a `help.getConfig` e o
usuário autenticado via `get_me`. A linha esperada é `P01: camada 237, help.getConfig e get_me OK`,
com um teste aprovado. O teste só abre a sessão A.


O fechamento de cada fatia tem evidência sanitizada, gates aplicáveis, registro no
[CHANGELOG](../CHANGELOG.md) e commit, na ordem do protocolo. A declaração integral depende
de todos os requisitos aplicáveis da referência, inclusive os que ainda estão bloqueados
pelo servidor. Consulte a [restrição de passkeys](https://core.telegram.org/api/passkeys) e os
[termos da API](https://core.telegram.org/api/terms) para os fluxos afetados.
