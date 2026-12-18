// Vetores de criptografia gravados ANTES das trocas de versao das bibliotecas (aes, ctr, sha1, sha2,
// hmac, pbkdf2, num-bigint). Cada valor foi calculado por uma implementacao independente
// (Python: hashlib e cryptography) e conferido com a saida do S-Gram na versao antiga.
// Se algum byte mudar depois de uma troca, a criptografia do protocolo MTProto mudou.

use sgram_crypto::hex::from_hex;
use sgram_crypto::{ObfuscatedCipher, aes, two_factor_auth};

fn padrao(n: usize, a: usize, b: usize) -> Vec<u8> {
    (0..n).map(|i| ((i * a + b) % 256) as u8).collect()
}

#[test]
fn sha1_vetores_conhecidos() {
    assert_eq!(
        sgram_crypto::sha1!(b"abc").to_vec(),
        from_hex("a9993e364706816aba3e25717850c26c9cd0d89d")
    );
    assert_eq!(
        sgram_crypto::sha1!(&padrao(200, 7, 3)).to_vec(),
        from_hex("892b673ca3c696ab13ab8aab3cf3abfbc3aaeb3b")
    );
    // Varias partes equivalem a uma so.
    assert_eq!(
        sgram_crypto::sha1!(b"a", b"bc"),
        sgram_crypto::sha1!(b"abc")
    );
}

#[test]
fn sha256_vetores_conhecidos() {
    assert_eq!(
        sgram_crypto::sha256!(b"abc").to_vec(),
        from_hex("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
    );
    assert_eq!(
        sgram_crypto::sha256!(&padrao(200, 7, 3)).to_vec(),
        from_hex("2c7e18c942ef065b526a2d4e5546283749cd3ddfb51d8fc71f42717363685f46")
    );
    assert_eq!(
        sgram_crypto::sha256!(b"a", b"bc"),
        sgram_crypto::sha256!(b"abc")
    );
}

#[test]
fn aes_ige_varios_blocos() {
    let key: [u8; 32] = padrao(32, 5, 1).try_into().unwrap();
    let iv: [u8; 32] = padrao(32, 11, 2).try_into().unwrap();
    let claro = padrao(96, 13, 5);
    let cifrado = from_hex(
        "5f8512b03a8acda8030ce6637c5fad166c4e963ec3ea3a1c782e79518957da3abfaa22ae8f2babf51a5789d0\
         7586bf3131d697feee1ed6129ab9946fbaf8dc5c17fa4a29a004e0a911e55a77cebfa3b41682eaa717b3b880\
         65c1647fa1b1201f",
    );

    let mut buffer = claro.clone();
    aes::ige_encrypt(&mut buffer, &key, &iv);
    assert_eq!(buffer, cifrado);

    aes::ige_decrypt(&mut buffer, &key, &iv);
    assert_eq!(buffer, claro);
}

#[test]
fn aes_ctr_do_transporte_ofuscado() {
    let init: [u8; 64] = padrao(64, 3, 9).try_into().unwrap();
    let claro = padrao(100, 17, 4);

    // Envio: 37 bytes e depois 63, para provar que o contador continua entre as chamadas.
    let mut cifra = ObfuscatedCipher::new(&init);
    let mut enviado = claro.clone();
    cifra.encrypt(&mut enviado[..37]);
    cifra.encrypt(&mut enviado[37..]);
    assert_eq!(
        enviado,
        from_hex(
            "1794b80a54e95eea2af1ae3148e0d02bcc889ddc7244e373787363d0af91fdd7c47f0f414e8477c0\
             24300a613e3d1ab945c48e57b55be6eaa6989d9f190f2624b6e9fb23eddc97dd249f1b11cd1150d1\
             fa927e4cf14692ab83d91dff9e846a4946f86993"
        )
    );

    // Recepcao usa a chave e o IV tirados do `init` invertido.
    let mut cifra = ObfuscatedCipher::new(&init);
    let mut recebido = claro.clone();
    cifra.decrypt(&mut recebido);
    assert_eq!(
        recebido,
        from_hex(
            "72d0083644c16c7a195e062d9f04b08ee9484059848c2e4f6e56494ace1dde79efaff50b5d02a6f0\
             160be7bcf467f06655e587825ba07598f950475403bc478c3440a9309026240fee2a083f74c5e895\
             54744cf1f7a1c6b65c09803af2791f1a97fc5c04"
        )
    );
}

// Primo seguro de 2048 bits do grupo 14 do RFC 3526, com g = 2. Conferido em Python (Miller-Rabin):
// p e (p-1)/2 sao primos e p % 8 == 7. Prova que o teste de primalidade da 2FA aceita um primo real
// de 2048 bits (os testes unitarios so usam primos pequenos) e recusa um numero que nao e primo seguro.
const P_RFC3526_2048: &str = concat!(
    "ffffffffffffffffc90fdaa22168c234c4c6628b80dc1cd129024e088a67cc74",
    "020bbea63b139b22514a08798e3404ddef9519b3cd3a431b302b0a6df25f1437",
    "4fe1356d6d51c245e485b576625e7ec6f44c42e9a637ed6b0bff5cb6f406b7ed",
    "ee386bfb5a899fa5ae9f24117c4b1fe649286651ece45b3dc2007cb8a163bf05",
    "98da48361c55d39a69163fa8fd24cf5f83655d23dca3ad961c62f356208552bb",
    "9ed529077096966d670c354e4abc9804f1746c08ca18217c32905e462e36ce3b",
    "e39e772c180e86039b2783a2ec07a28fb5c55df06f4c52c9de2bcbf695581718",
    "3995497cea956ae515d2261898fa051015728e5a8aacaa68ffffffffffffffff",
);

#[test]
fn check_p_and_g_com_primo_seguro_de_2048_bits() {
    let p = from_hex(P_RFC3526_2048);
    assert_eq!(p.len(), 256);
    assert!(two_factor_auth::check_p_and_g(&p, &2));

    // p - 2 e impar, mas composto (conferido em Python).
    let mut menos_dois = p.clone();
    *menos_dois.last_mut().unwrap() -= 2;
    assert!(!two_factor_auth::check_p_and_g(&menos_dois, &2));
}
