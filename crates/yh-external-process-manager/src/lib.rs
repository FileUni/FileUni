pub mod manager;
pub use manager::{
    ExternalProcessManager, ExternalProcessPermit, ProcessManagerConfig, ProcessManagerStatus,
    TaskPriority, get_global_manager, init_global_manager,
};
