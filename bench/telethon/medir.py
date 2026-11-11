"""G4 — medição de download do Telethon, para comparar com o S-Gram.

NÃO faz parte do motor. Roda num ambiente isolado (venv fora do repositório), só para a medição.
Versões fixadas em requirements.txt (Telethon 1.45.0 + cryptg 0.6.0).

Uso (PowerShell, com TG_ID, TG_HASH e SGRAM_TELETHON_SESSAO definidos):
    python medir.py login                 # uma vez: pede o telefone e o código da conta de teste
    python medir.py medir <canal> <id>    # baixa para a memória, confere e imprime o tempo

Os bytes esperados seguem (i * 31) % 251, o mesmo padrão do S-Gram.
"""
import asyncio
import os
import sys
import time

from telethon import TelegramClient
import telethon.crypto.aes as aes_backend


def padrao(n: int) -> bytes:
    periodo = bytes((i * 31) % 251 for i in range(251))
    vezes = n // 251 + 1
    return (periodo * vezes)[:n]


def cliente() -> TelegramClient:
    sessao = os.environ.get("SGRAM_TELETHON_SESSAO", "").strip()
    api_id = os.environ.get("TG_ID", "").strip()
    api_hash = os.environ.get("TG_HASH", "").strip()
    if not sessao or not api_id or not api_hash:
        sys.exit("defina TG_ID, TG_HASH e SGRAM_TELETHON_SESSAO")
    if os.path.basename(sessao).lower().startswith("sgram"):
        sys.exit("recusado: use uma sessão própria do Telethon, não a do S-Gram")
    return TelegramClient(sessao, int(api_id), api_hash)


async def medir(canal: str, msg_id: int) -> None:
    async with cliente() as client:
        if not await client.is_user_authorized():
            sys.exit("sessão não autorizada: rode 'python medir.py login'")
        alvo = await client.get_entity(canal.lstrip("@"))
        msg = await client.get_messages(alvo, ids=msg_id)
        if msg is None or msg.media is None:
            sys.exit("mensagem sem mídia")
        inicio = time.perf_counter()
        dados = await client.download_media(msg, file=bytes)
        segundos = time.perf_counter() - inicio
        if dados != padrao(len(dados)):
            sys.exit("conteúdo baixado diferente do esperado")
        mib = len(dados) / (1024 * 1024)
        cryptg = aes_backend.cryptg is not None
        print(f"telethon id={msg_id} bytes={len(dados)} segundos={segundos:.3f} "
              f"MiB/s={mib / segundos:.2f} cryptg={cryptg}")


def main() -> None:
    if len(sys.argv) >= 2 and sys.argv[1] == "login":
        with cliente():  # o "with" chama start(), que pergunta telefone e código no terminal
            print("login ok")
        return
    if len(sys.argv) == 4 and sys.argv[1] == "medir":
        asyncio.run(medir(sys.argv[2], int(sys.argv[3])))
        return
    sys.exit("uso: medir.py login | medir <canal> <id>")


if __name__ == "__main__":
    main()
