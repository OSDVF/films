use super::*;

#[test]
fn strips_ports() {
    assert_eq!(host_only("localhost"), "localhost");
    assert_eq!(host_only("localhost:8080"), "localhost");
    assert_eq!(host_only("127.0.0.1:8080"), "127.0.0.1");
    assert_eq!(host_only("[::1]:8080"), "::1");
    assert_eq!(host_only("::1"), "::1");
    assert_eq!(host_only("example.com"), "example.com");
}
