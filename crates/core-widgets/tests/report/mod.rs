// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

pub fn failures() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let text = info.to_string().replace('%', "%25").replace('\n', "%0A");
        println!("\n::error title=Live test::{text}");
        usual(info);
    }));
}
