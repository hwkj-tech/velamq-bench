use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::{BenchConfig, BrokerProtocol, Workload, WorkloadKind};

// Keep only the resolved endpoint here. Broker passwords and TLS keys stay
// in their profile, and historical reports survive profile edits/deletion.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BrokerEndpoint {
    pub host: String,
    pub port: u16,
    pub protocol: BrokerProtocol,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorkloadSnapshot {
    #[serde(flatten)]
    pub workload: Workload,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub broker_endpoint: Option<BrokerEndpoint>,
}

impl WorkloadSnapshot {
    pub(crate) fn summary(self) -> BenchConfig {
        let mut config = self.workload.summary_config();
        if !config.mode.is_request() {
            if let Some(endpoint) = self.broker_endpoint {
                config.host = endpoint.host;
                config.port = endpoint.port;
                config.protocol = endpoint.protocol;
            } else {
                // Previous snapshots did not store the endpoint.
                config.host.clear();
                config.port = 0;
            }
        }
        config
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Run {
    pub id: String,
    pub scenario_id: Option<String>,
    pub name: String,
    pub tags: Vec<String>,
    pub description: String,
    pub status: RunStatus,
    pub started_at: DateTime<Utc>,
    pub stopped_at: Option<DateTime<Utc>>,
    pub workloads: Vec<RunWorkload>,
    pub baseline_of_scenario_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunWorkload {
    pub id: String,
    pub run_id: String,
    pub workload_id: String,
    pub kind: WorkloadKind,
    pub config_snapshot_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Pending,
    Running,
    Completed,
    Stopped,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Annotation {
    pub id: String,
    pub run_id: String,
    pub run_workload_id: Option<String>,
    pub ts: DateTime<Utc>,
    pub category: AnnotationCategory,
    pub title: String,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AnnotationCategory {
    Manual,
    BrokerEvent,
    SlaBreach,
    ConfigChange,
}
