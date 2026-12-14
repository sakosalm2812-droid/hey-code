// src-tauri/src/mesh/webrtc.rs
// WebRTC signaling and data channels for mesh communication

use webrtc::{
    api::{APIBuilder, API},
    peer_connection::{RTCPeerConnection, peer_connection_state::RTCPeerConnectionState},
    data_channel::{RTCDataChannel, data_channel_init::RTCDataChannelInit},
    ice_transport::{ice_candidate::RTCIceCandidate, ice_server::RTCIceServer},
    sdp::session_description::RTCSessionDescription,
    Error as WebrtcError,
};
use std::sync::{Arc, Mutex, atomic::{AtomicU32, Ordering}};
use tokio::sync::mpsc;
use dashmap::DashMap;

#[derive(Debug, Clone)]
pub enum MeshError {
    ChannelNotFound,
    WebRTCError(String),
    SignalError(String),
}

impl std::fmt::Display for MeshError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MeshError::ChannelNotFound => write!(f, "Channel not found"),
            MeshError::WebRTCError(e) => write!(f, "WebRTC error: {}", e),
            MeshError::SignalError(e) => write!(f, "Signal error: {}", e),
        }
    }
}

impl std::error::Error for MeshError {}

impl From<WebrtcError> for MeshError {
    fn from(err: WebrtcError) -> Self {
        MeshError::WebRTCError(err.to_string())
    }
}

#[derive(Debug, Clone)]
pub struct WebRTCConfig {
    pub stun_servers: Vec<String>,
    pub ice_servers: Vec<String>,
}

impl Default for WebRTCConfig {
    fn default() -> Self {
        Self {
            stun_servers: vec![
                "stun:stun.l.google.com:19302".to_string(),
                "stun:stun1.l.google.com:19302".to_string(),
            ],
            ice_servers: vec![],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignalingMessage {
    pub from: String,
    pub to: String,
    pub message_type: SignalingType,
    pub payload: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SignalingType {
    Offer,
    Answer,
    IceCandidate,
    Data,
    Ping,
    Pong,
    Close,
}

pub struct MeshConnection {
    pub peer_id: String,
    pub peer_connection: Arc<RTCPeerConnection>,
    pub control_channel: Option<Arc<RTCDataChannel>>,
    pub sensor_channel: Option<Arc<RTCDataChannel>>,
    pub signaling_tx: mpsc::UnboundedSender<SignalingMessage>,
    pub connected: bool,
}

impl MeshConnection {
    pub async fn new(peer_id: String, config: WebRTCConfig) -> Result<Self, MeshError> {
        let api = APIBuilder::new().build();

        let icecandidates = vec![
            RTCIceCandidate {
                candidate: format!("stun:{}", config.stun_servers.get(0).unwrap_or(&"stun.l.google.com:19302".to_string())),
                sdp_mid: None,
                sdp_mlineindex: None,
                username: None,
                priority: None,
                foundation: None,
                port: None,
                protocol: None,
                related_port: None,
                ufrag: None,
                type_: None,
                url: None,
                component: None,
            },
        ];

        let peer_connection = Arc::new(api.new_peer_connection(webrtc::peer_connection::RTCConfiguration {
            ice_candidates: Some(icecandidates),
            ice_servers: vec![],
            bundle_policy: webrtc::sdp::bundle_policy::RTCBundlePolicy::MaxBundle,
            rtcp_mux_policy: webrtc::sdp::rtcp_mux_policy::RTCRmcpMuxPolicy::Require,
            ..Default::default()
        }).await?);

        let (signaling_tx, mut signaling_rx) = mpsc::unbounded_channel();

        let control_channel = peer_connection.create_data_channel("control", Some(RTCDataChannelInit {
            ordered: true,
            max_retransmits: None,
            protocol: Some("hey-mesh-control".to_string()),
            negotiated: Some(true),
            id: Some(0),
            ..Default::default()
        })).await?;

        let sensor_channel = peer_connection.create_data_channel("sensor", Some(RTCDataChannelInit {
            ordered: Some(false),
            max_retransmits: Some(0),
            protocol: Some("hey-mesh-sensor".to_string()),
            negotiated: Some(true),
            id: Some(1),
            ..Default::default()
        })).await?;

        Ok(Self {
            peer_id,
            peer_connection,
            control_channel: Some(Arc::new(control_channel)),
            sensor_channel: Some(Arc::new(sensor_channel)),
            signaling_tx,
            connected: false,
        })
    }

    pub async fn create_offer(&self) -> Result<String, MeshError> {
        let sdp = self.peer_connection.create_offer(Some(webrtc::sdp::session_description::RTCSessionDescriptionInit {
            type_: "offer".to_string(),
            sdp: None,
            semantic_version: None,
        })).await?;
        self.peer_connection.set_local_description(sdp.clone()).await?;
        Ok(sdp.sdp.unwrap_or_default())
    }

    pub async fn set_answer(&self, answer: &str) -> Result<(), MeshError> {
        let sdp = webrtc::sdp::session_description::RTCSessionDescription {
            type_: "answer".to_string(),
            sdp: Some(answer.to_string()),
            semantic_version: None,
        };
        self.peer_connection.set_remote_description(sdp).await?;
        self.connected = true;
        Ok(())
    }

    pub async fn send_ice_candidate(&self, candidate: RTCIceCandidate) -> Result<(), MeshError> {
        self.peer_connection.add_ice_candidate(candidate).await?;
        Ok(())
    }
}

pub struct WebRTCManager {
    connections: Arc<DashMap<String, MeshConnection>>,
    local_device_id: Option<String>,
    config: WebRTCConfig,
    signaling_server: Option<String>,
}

impl WebRTCManager {
    pub fn new() -> Self {
        Self {
            connections: Arc::new(DashMap::new()),
            local_device_id: None,
            config: WebRTCConfig::default(),
            signaling_server: None,
        }
    }

    pub async fn initialize(&mut self, device_id: String, signaling_server: Option<String>) -> Result<(), MeshError> {
        self.local_device_id = Some(device_id);
        self.signaling_server = signaling_server;
        Ok(())
    }

    pub async fn connect(&self, peer_id: String) -> Result<MeshConnection, MeshError> {
        if let Some(conn) = self.connections.get(&peer_id) {
            return Ok(conn.value().clone());
        }

        let conn = MeshConnection::new(peer_id.clone(), self.config.clone()).await?;
        self.connections.insert(peer_id, conn.clone());
        Ok(conn)
    }

    pub async fn send_data(&self, peer_id: &str, channel: &str, data: &[u8]) -> Result<(), MeshError> {
        let conn = self.connections.get(peer_id).ok_or(MeshError::ChannelNotFound)?;

        match channel {
            "control" => {
                if let Some(ch) = &conn.control_channel {
                    let _ = ch.send(data.to_vec()).await.map_err(|e| MeshError::WebRTCError(e.to_string()))?;
                }
            }
            "sensor" => {
                if let Some(ch) = &conn.sensor_channel {
                    let _ = ch.send(data.to_vec()).await.map_err(|e| MeshError::WebRTCError(e.to_string()))?;
                }
            }
            _ => return Err(MeshError::ChannelNotFound),
        }

        Ok(())
    }

    pub fn active_sessions(&self) -> u32 {
        self.connections.len() as u32
    }

    pub async fn shutdown(&self) -> Result<(), MeshError> {
        for (_, conn) in self.connections.iter() {
            let _ = conn.peer_connection.close().await;
        }
        Ok(())
    }
}