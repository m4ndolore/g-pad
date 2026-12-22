#[cfg(unix)]
#[test]
fn installer_and_doctor_distinguish_unreachable_tablets_from_rejected_keys() {
    let output = std::process::Command::new("bash")
        .arg("scripts/test-rm2-login.sh")
        .output()
        .expect("run the tablet login checks");
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}
