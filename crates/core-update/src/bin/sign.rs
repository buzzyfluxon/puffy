// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use base64::Engine;

fn main() {
    let path = std::env::args()
        .nth(1)
        .expect("usage: sign <checksum file>");
    let secret = std::env::var("MINISIGN_SECRET_KEY").expect("MINISIGN_SECRET_KEY is not set");
    let payload = std::fs::read(&path).expect("failed to read the file to sign");
    let seed = parse_seed(secret.trim())
        .expect("MINISIGN_SECRET_KEY must be a 32-byte Ed25519 seed (hex or base64)");

    let signing_key = ed25519_dalek::SigningKey::from_bytes(&seed);
    let signature = ed25519_dalek::Signer::sign(&signing_key, &payload);
    let encoded = base64::engine::general_purpose::STANDARD.encode(signature.to_bytes());
    let output = format!("{path}.sig");
    std::fs::write(&output, format!("{encoded}\n")).expect("failed to write the signature");
    println!("wrote {output}");
}

fn parse_seed(text: &str) -> Option<[u8; 32]> {
    let bytes = if text.len() >= 64 && text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        hex::decode(text).ok()?
    } else {
        base64::engine::general_purpose::STANDARD
            .decode(text)
            .ok()?
    };
    bytes.get(..32)?.try_into().ok()
}
