use super::*;

#[test]
fn accepts_only_the_proto3_json_range() {
    // 0001-01-01T00:00:00Z ..= 9999-12-31T23:59:59Z
    assert!(
        timestamp_to_chrono(&Timestamp {
            seconds: -62_135_596_800,
            nanos: 0
        })
        .is_ok()
    );
    assert!(
        timestamp_to_chrono(&Timestamp {
            seconds: 253_402_300_799,
            nanos: 0
        })
        .is_ok()
    );

    assert!(
        timestamp_to_chrono(&Timestamp {
            seconds: -62_135_596_801,
            nanos: 0
        })
        .is_err()
    );
    assert!(
        timestamp_to_chrono(&Timestamp {
            seconds: 253_402_300_800,
            nanos: 0
        })
        .is_err()
    );
    // Negative nanos must not be reinterpreted as a huge unsigned value.
    assert!(
        timestamp_to_chrono(&Timestamp {
            seconds: 0,
            nanos: -1
        })
        .is_err()
    );
}
