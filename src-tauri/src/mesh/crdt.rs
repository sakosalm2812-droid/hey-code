// src-tauri/src/mesh/crdt.rs
// CRDT implementation for conflict-free replicated data types

use yrs::{Doc, Transact, Map, Array, Text, XmlFragment, StateVector};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CRDTConfig {
    pub max_history: usize,
    pub gc_interval_ms: u64,
    pub sync_interval_ms: u64,
}

pub struct MeshCRDT {
    doc: Doc,
    clipboard: Map,
    handoff_state: Map,
    agent_memory: Map,
    spatial_anchors: Map,
}

impl MeshCRDT {
    pub fn new() -> Self {
        let doc = Doc::new();
        let clipboard = doc.get_or_insert_map("clipboard");
        let handoff_state = doc.get_or_insert_map("handoff");
        let agent_memory = doc.get_or_insert_map("agent_memory");
        let spatial_anchors = doc.get_or_insert_map("spatial_anchors");

        Self {
            doc,
            clipboard,
            handoff_state,
            agent_memory,
            spatial_anchors,
        }
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct ClipboardEntry {
        pub content: String,
        pub device_id: String,
        pub timestamp: u64,
        pub vector_clock: HashMap<String, u64>,
    }

    pub fn set_clipboard(&self, device_id: &str, content: String) {
        let mut txn = self.doc.transact_mut();
        let clipboard = txn.get_map("clipboard");

        let entry = serde_json::to_value(ClipboardEntry {
            content,
            device_id: device_id.to_string(),
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64,
            vector_clock: self.get_vector_clock(device_id),
        }).unwrap();

        clipboard.insert(&mut txn, "current", entry);
    }

    pub fn append_handoff_chunk(&self, chunk: serde_json::Value) {
        let mut txn = self.doc.transact_mut();
        let array = txn.get_array("handoff_chunks");
        array.push_back(&mut txn, chunk);
    }

    pub fn set_agent_memory(&self, agent_id: &str, key: &str, value: serde_json::Value) {
        let mut txn = self.doc.transact_mut();
        let agent_map = txn.get_or_insert_map("agent_memory");
        let agent_doc = agent_map.get_or_insert_map(&mut txn, agent_id);
        agent_doc.insert(&mut txn, key, value);
    }

    pub fn get_vector_clock(&self, device_id: &str) -> HashMap<String, u64> {
        let mut txn = self.doc.transact();
        let clipboard = txn.get_map("clipboard");

        let mut clock = HashMap::new();
        if let Some(entry) = clipboard.get::<_, serde_json::Value>(&txn, "current") {
            if let Ok(entry) = entry.as_object() {
                if let Some(vc) = entry.get("vector_clock").and_then(|v| v.as_object()) {
                    for (id, ts) in vc {
                        clock.insert(id.clone(), ts.as_u64().unwrap_or(0));
                    }
                }
            }
        }
        clock.entry(device_id.to_string()).or_insert(0);
        clock
    }

    pub fn get_state_vector(&self) -> StateVector {
        self.doc.state_vector()
    }

    pub fn encode_update(&self, state_vector: &StateVector) -> Vec<u8> {
        self.doc.encode_state_as_update(state_vector)
    }

    pub fn apply_update(&self, update: &[u8]) -> Result<(), String> {
        self.doc.apply_update(update).map_err(|e| e.to_string())
    }
}