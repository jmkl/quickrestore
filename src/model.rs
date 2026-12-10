#[derive(Debug, Clone)]
pub enum Status {
    Idle,
    Processing,
    Error,
}

#[macro_export]
macro_rules! ps {
    ($self:ident,$stat:path,$status:expr) => {
        $self.ps_status.processing_status = $stat;
        $self.ps_status.status = $status;
    };
    ($proc:expr,$stat:expr,$sel:expr) => {{
        let mut p = ProgressStatus::new($proc, $stat);
        p.has_selection = $sel;
        p
    }};
    ($proc:expr,$stat:expr) => {
        ProgressStatus::new($proc, $stat)
    };

    ($stat:expr) => {
        ProgressStatus::new(Status::Error, $stat)
    };
}
#[derive(Debug, Clone)]
pub struct ProgressStatus {
    pub processing_status: Status,
    pub status: String,
    pub has_selection: bool,
}

impl ProgressStatus {
    pub fn new(processing_status: Status, status: impl Into<String>) -> Self {
        Self {
            processing_status,
            status: status.into(),
            has_selection: false,
        }
    }
    pub fn get_status(&self) -> String {
        self.status.to_string()
    }
    pub fn has_selection(&self) -> bool {
        self.has_selection
    }
    pub fn is_processing(&self) -> bool {
        match self.processing_status {
            Status::Processing => true,
            _ => false,
        }
    }
}
pub enum Cmd {
    SendText(String),
}
