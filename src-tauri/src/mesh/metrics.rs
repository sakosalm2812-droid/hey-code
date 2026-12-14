// src-tauri/src/mesh/metrics.rs
// Performance metrics collection and analysis

use std::time::{SystemTime, UNIX_EPOCH, Duration};
use std::sync::{Arc, Mutex};
use serde::{Serialize, Deserialize};
use std::collections::HashMap;
use tokio::sync::broadcast;
use tokio::time::interval;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeshMetrics {
    pub timestamp: u64,
    pub device_id: String,
    pub network: NetworkMetrics,
    pub compute: ComputeMetrics,
    pub storage: StorageMetrics,
    pub mesh: MeshLayerMetrics,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkMetrics {
    pub latency_ms: u32,
    pub bandwidth_mbps: u32,
    pub packet_loss_percent: f32,
    pub jitter_ms: u32,
    pub connections_active: u32,
    pub bytes_sent: u64,
    pub bytes_received: u64,
    pub packets_sent: u64,
    pub packets_received: u64,
    pub retransmissions: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComputeMetrics {
    pub cpu_usage_percent: f32,
    pub memory_usage_percent: f32,
    pub gpu_usage_percent: Option<f32>,
    pub gpu_memory_usage_percent: Option<f32>,
    pub tasks_queued: u32,
    pub tasks_running: u32,
    pub tasks_completed: u64,
    pub tasks_failed: u64,
    pub avg_task_latency_ms: f64,
    pub hcu_consumed: u64,
    pub hcu_earned: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageMetrics {
    pub disk_usage_percent: f32,
    pub read_iops: u32,
    pub write_iops: u32,
    pub read_throughput_mbps: f32,
    pub write_throughput_mbps: f32,
    pub available_gb: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeshLayerMetrics {
    pub clipboard_sync_latency_ms: u64,
    pub clipboard_sync_success_rate: f32,
    pub handoff_duration_ms: u64,
    pub handoff_success_rate: f32,
    pub compute_offload_latency_ms: u64,
    pub compute_offload_success_rate: f32,
    pub spatial_update_latency_ms: u64,
    pub ghost_cursor_latency_ms: u64,
    pub agent_deploy_duration_ms: u64,
    pub agent_health_score: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AggregatedMetrics {
    pub time_window_ms: u64,
    pub device_count: u32,
    pub avg_network_latency_ms: f64,
    pub avg_bandwidth_mbps: f64,
    pub total_bytes_transferred: u64,
    pub avg_cpu_usage: f64,
    pub avg_memory_usage: f64,
    pub total_tasks_completed: u64,
    pub total_hcu_transferred: u64,
    pub mesh_health_score: f64,
    pub layer_scores: HashMap<String, f64>,
}

pub struct MetricsCollector {
    metrics: Arc<Mutex<Vec<MeshMetrics>>>,
    max_history: usize,
    tx: broadcast::Sender<MeshMetrics>,
    aggregation_interval_ms: u64,
}

impl MetricsCollector {
    pub fn new(max_history: usize, aggregation_interval_ms: u64) -> Self {
        let (tx, _) = broadcast::channel(10000);
        Self {
            metrics: Arc::new(Mutex::new(Vec::new())),
            max_history,
            tx,
            aggregation_interval_ms,
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<MeshMetrics> {
        self.tx.subscribe()
    }

    pub fn record(&self, metrics: MeshMetrics) -> Result<(), String> {
        let mut history = self.metrics.lock().unwrap();

        let _ = self.tx.send(metrics.clone());

        history.push(metrics);

        if history.len() > self.max_history {
            history.drain(0..history.len() - self.max_history);
        }

        Ok(())
    }

    pub fn get_metrics(&self, device_id: Option<&str>, since: Option<u64>) -> Vec<MeshMetrics> {
        let history = self.metrics.lock().unwrap();
        history.iter()
            .filter(|m| device_id.map_or(true, |d| m.device_id == d))
            .filter(|m| since.map_or(true, |s| m.timestamp >= s))
            .cloned()
            .collect()
    }

    pub fn aggregate(&self, window_ms: u64) -> AggregatedMetrics {
        let history = self.metrics.lock().unwrap();
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64;
        let window_start = now.saturating_sub(window_ms);

        let recent: Vec<_> = history.iter()
            .filter(|m| m.timestamp >= window_start)
            .collect();

        let device_count = recent.iter()
            .map(|m| &m.device_id)
            .collect::<std::collections::HashSet<_>>()
            .len() as u32;

        let mut layer_scores = HashMap::new();

        if !recent.is_empty() {
            let count = recent.len() as f64;

            layer_scores.insert("clipboard".to_string(),
                recent.iter().map(|m| m.mesh.clipboard_sync_success_rate as f64).sum::<f64>() / count);
            layer_scores.insert("handoff".to_string(),
                recent.iter().map(|m| m.mesh.handoff_success_rate as f64).sum::<f64>() / count);
            layer_scores.insert("compute".to_string(),
                recent.iter().map(|m| m.mesh.compute_offload_success_rate as f64).sum::<f64>() / count);
            layer_scores.insert("spatial".to_string(),
                recent.iter().map(|m| m.mesh.ghost_cursor_latency_ms as f64).sum::<f64>() / count);
            layer_scores.insert("agent".to_string(),
                recent.iter().map(|m| m.mesh.agent_health_score as f64).sum::<f64>() / count);
        }

        let mesh_health_score = if !layer_scores.is_empty() {
            layer_scores.values().sum::<f64>() / layer_scores.len() as f64
        } else { 0.0 };

        AggregatedMetrics {
            time_window_ms: window_ms,
            device_count,
            avg_network_latency_ms: if !recent.is_empty() {
                recent.iter().map(|m| m.network.latency_ms as f64).sum::<f64>() / recent.len() as f64
            } else { 0.0 },
            avg_bandwidth_mbps: if !recent.is_empty() {
                recent.iter().map(|m| m.network.bandwidth_mbps as f64).sum::<f64>() / recent.len() as f64
            } else { 0.0 },
            total_bytes_transferred: recent.iter()
                .map(|m| m.network.bytes_sent + m.network.bytes_received).sum(),
            avg_cpu_usage: if !recent.is_empty() {
                recent.iter().map(|m| m.compute.cpu_usage_percent as f64).sum::<f64>() / recent.len() as f64
            } else { 0.0 },
            avg_memory_usage: if !recent.is_empty() {
                recent.iter().map(|m| m.compute.memory_usage_percent as f64).sum::<f64>() / recent.len() as f64
            } else { 0.0 },
            total_tasks_completed: recent.iter().map(|m| m.compute.tasks_completed).sum(),
            total_hcu_transferred: recent.iter().map(|m| m.compute.hcu_consumed + m.compute.hcu_earned).sum(),
            mesh_health_score,
            layer_scores,
        }
    }

    pub fn start_aggregation(&self) {
        let collector = self.clone();
        tokio::spawn(async move {
            let mut interval = interval(Duration::from_millis(collector.aggregation_interval_ms));
            loop {
                interval.tick().await;
                let agg = collector.aggregate(collector.aggregation_interval_ms);
                tracing::info!("Mesh metrics aggregation: {:?}", agg);
            }
        });
    }
}

impl Clone for MetricsCollector {
    fn clone(&self) -> Self {
        Self {
            metrics: self.metrics.clone(),
            max_history: self.max_history,
            tx: self.tx.clone(),
            aggregation_interval_ms: self.aggregation_interval_ms,
        }
    }
}