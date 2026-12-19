//! Generated Rust bindings for the shared r2p Protobuf v1 schemas.

/// Types generated from `protocol/r2p/v1/*.proto`.
pub mod v1 {
    include!(concat!(env!("OUT_DIR"), "/r2p.v1.rs"));
}

pub const PROTOCOL_MAJOR: u32 = 1;
pub const PROTOCOL_MINOR: u32 = 0;
pub const PROTOCOL_PATCH: u32 = 0;

/// Protocol version advertised by this build.
pub fn protocol_version() -> v1::ProtocolVersion {
    v1::ProtocolVersion {
        major: PROTOCOL_MAJOR,
        minor: PROTOCOL_MINOR,
        patch: PROTOCOL_PATCH,
    }
}

#[cfg(test)]
mod tests {
    use prost::Message;

    use super::protocol_version;
    use super::v1;

    #[test]
    fn protocol_version_is_v1() {
        let version = protocol_version();
        assert_eq!(version.major, 1);
        assert_eq!(version.minor, 0);
        assert_eq!(version.patch, 0);
    }

    #[test]
    fn session_hello_round_trips() {
        let hello = v1::ClientHello {
            device: Some(v1::DeviceInfo {
                device_id: "client-1".to_owned(),
                display_name: "Phone".to_owned(),
                platform: "android".to_owned(),
                app_version: "0.1.0".to_owned(),
                protocol_version: Some(protocol_version()),
            }),
            capabilities: Some(v1::Capabilities {
                screen_stream: true,
                audio_stream: true,
                gamepad: true,
                max_gamepad_slots: 4,
                video_codecs: vec!["h264".to_owned()],
                audio_codecs: vec!["opus".to_owned()],
            }),
            client_nonce: vec![1, 2, 3, 4],
        };

        let bytes = hello.encode_to_vec();
        let decoded = v1::ClientHello::decode(bytes.as_slice()).expect("decode hello");

        assert_eq!(decoded, hello);
    }

    #[test]
    fn input_message_round_trips() {
        let message = v1::InputMessage {
            sequence: 42,
            payload: Some(v1::input_message::Payload::MouseMove(v1::MouseMove {
                delta_x: 12.5,
                delta_y: -3.25,
            })),
        };

        let bytes = message.encode_to_vec();
        let decoded = v1::InputMessage::decode(bytes.as_slice()).expect("decode input");

        assert_eq!(decoded, message);
    }
}
