// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(key), Some(sums), Some(sig)) = (args.next(), args.next(), args.next()) else {
        eprintln!("usage: verify <public-key-hex> <SHA256SUMS> <SHA256SUMS.sig>");
        std::process::exit(2);
    };
    let key = std::fs::read_to_string(&key).unwrap_or(key);
    let key = core_update::VerifyingKey::from_hex(key.trim()).expect("invalid public key");
    let checksums = std::fs::read(&sums).expect("cannot read the checksum file");
    let signature = std::fs::read_to_string(&sig).expect("cannot read the signature file");
    match core_update::verify_signature(&checksums, &signature, &key) {
        Ok(()) => println!("signature OK"),
        Err(error) => {
            eprintln!("signature FAILED: {error}");
            std::process::exit(1);
        }
    }
}
