// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]

use std::process::Command;

#[test]
fn cli_renders_sets_gets_and_validates_grub_default() {
    // Arrange
    let bin = env!("CARGO_BIN_EXE_sigmaos-grub-configurator");
    let dir = std::env::temp_dir().join(format!(
        "sigmaos-grub-cfg-it-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let cfg = dir.join("grub");

    // Act
    let def = Command::new(bin)
        .arg("render-default")
        .output()
        .expect("render-default");
    assert!(def.status.success());
    std::fs::write(&cfg, &def.stdout).unwrap();
    let set = Command::new(bin)
        .args(["set", cfg.to_str().unwrap(), "GRUB_TIMEOUT", "10"])
        .output()
        .expect("set");
    let get = Command::new(bin)
        .args(["get", cfg.to_str().unwrap(), "GRUB_TIMEOUT"])
        .output()
        .expect("get");
    let val = Command::new(bin)
        .args(["validate", cfg.to_str().unwrap()])
        .output()
        .expect("validate");
    let bad_set = Command::new(bin)
        .args(["set", cfg.to_str().unwrap(), "GRUB_TIMEOUT", "abc"])
        .output()
        .expect("bad set");
    let bad_val = Command::new(bin)
        .args(["validate", cfg.to_str().unwrap()])
        .output()
        .expect("bad validate");

    // Assert
    assert!(set.status.success());
    assert!(bad_set.status.success());
    assert_eq!(String::from_utf8_lossy(&get.stdout).trim(), "10");
    assert!(val.status.success());
    assert!(String::from_utf8_lossy(&def.stdout).contains("GRUB_DISTRIBUTOR=\"SigmaOS\""));
    assert!(!bad_val.status.success());
    let _ = std::fs::remove_dir_all(&dir);
}
