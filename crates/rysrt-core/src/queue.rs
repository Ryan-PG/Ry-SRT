use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Queued,
    Decoding,
    LoadingModel,
    Transcribing,
    Paused,
    Completed,
    Cancelled,
    Interrupted,
    Failed,
}

impl JobStatus {
    pub fn is_active(self) -> bool {
        matches!(
            self,
            Self::Queued | Self::Decoding | Self::LoadingModel | Self::Transcribing | Self::Paused
        )
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Decoding => "decoding",
            Self::LoadingModel => "loading_model",
            Self::Transcribing => "transcribing",
            Self::Paused => "paused",
            Self::Completed => "completed",
            Self::Cancelled => "cancelled",
            Self::Interrupted => "interrupted",
            Self::Failed => "failed",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Job {
    pub id: String,
    pub input_path: PathBuf,
    pub filename: String,
    pub model: String,
    pub language: String,
    pub format: String,
    pub status: JobStatus,
    pub progress: Option<u8>,
    pub remaining_seconds: Option<u64>,
    pub output_srt: Option<PathBuf>,
    pub output_txt: Option<PathBuf>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct QueueStore {
    pub next_seq: u64,
    pub jobs: VecDeque<Job>,
}

impl QueueStore {
    pub fn load_and_recover(state_dir: &Path) -> Self {
        let path = state_dir.join("queue.json");
        let Ok(raw) = fs::read_to_string(&path) else {
            return Self {
                next_seq: 1,
                jobs: VecDeque::new(),
            };
        };
        let mut store: Self = serde_json::from_str(&raw).unwrap_or(Self {
            next_seq: 1,
            jobs: VecDeque::new(),
        });
        // Any job left active across a process crash is marked Interrupted so UI/CLI never lies.
        for job in &mut store.jobs {
            if job.status.is_active() {
                job.status = JobStatus::Interrupted;
            }
        }
        let _ = store.save(state_dir);
        store
    }

    pub fn save(&self, state_dir: &Path) -> std::io::Result<()> {
        fs::create_dir_all(state_dir)?;
        let tmp = state_dir.join("queue.json.tmp");
        let path = state_dir.join("queue.json");
        fs::write(&tmp, serde_json::to_string_pretty(self).unwrap_or_default())?;
        fs::rename(&tmp, &path)?;
        Ok(())
    }

    pub fn enqueue(
        &mut self,
        input_path: PathBuf,
        model: String,
        language: String,
        format: String,
    ) -> Job {
        let id = format!("job-{}", self.next_seq.max(1));
        self.next_seq = self.next_seq.max(1) + 1;
        let filename = input_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("media")
            .to_string();
        let job = Job {
            id,
            input_path,
            filename,
            model,
            language,
            format,
            status: JobStatus::Queued,
            progress: Some(0),
            remaining_seconds: None,
            output_srt: None,
            output_txt: None,
            error: None,
        };
        self.jobs.push_back(job.clone());
        job
    }

    pub fn active_count(&self) -> usize {
        self.jobs.iter().filter(|j| j.status.is_active()).count()
    }

    pub fn find_mut(&mut self, id: &str) -> Option<&mut Job> {
        self.jobs.iter_mut().find(|j| j.id == id)
    }

    pub fn find(&self, id: &str) -> Option<&Job> {
        self.jobs.iter().find(|j| j.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_queue_recovery_marks_interrupted() {
        let dir = std::env::temp_dir().join(format!("rysrt_q_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut q = QueueStore {
            next_seq: 1,
            jobs: VecDeque::new(),
        };
        let j = q.enqueue(
            PathBuf::from("test.mp4"),
            "en-fa".into(),
            "auto".into(),
            "SRT".into(),
        );
        q.find_mut(&j.id).unwrap().status = JobStatus::Transcribing;
        q.save(&dir).unwrap();

        let recovered = QueueStore::load_and_recover(&dir);
        assert_eq!(recovered.jobs[0].status, JobStatus::Interrupted);
        let _ = fs::remove_dir_all(&dir);
    }
}
