//! Classic actors (`org.apache.pekko.actor`): paths and addresses, then the runtime (system, cells with
//! mailbox and lifecycle, children registry, `Props`/context, supervision).

pub(crate) mod actor_ref;
mod address;
#[cfg(test)]
mod async_creation_tests;
mod behavior;
pub(crate) mod cell;
pub(crate) mod children;
mod deploy;
mod deployer;
mod deployment;
mod errors;
pub mod execution_context;
pub mod failure;
#[cfg(test)]
pub(crate) mod guardian_failure_tests;
#[cfg(test)]
mod guardian_termination_tests;
#[cfg(test)]
mod init_failure_tests;
pub(crate) mod jstring;
#[cfg(test)]
mod mailbox_view_tests;
#[cfg(test)]
mod nonblocking_mailbox_tests;
mod path;
#[cfg(test)]
pub(crate) mod pekko_names_tests;
pub mod props;
#[cfg(test)]
mod publish_during_handover_tests;
mod receive_timeout;
#[cfg(test)]
mod refailure_tests;
#[cfg(test)]
mod release_during_publication_tests;
pub(crate) mod repointable;
#[cfg(test)]
mod restart_send_tests;
pub mod scheduler;
pub(crate) mod scheduler_settings;
#[cfg(test)]
mod scheduler_tests;
pub mod selection;
#[cfg(test)]
mod spawn_during_shutdown_tests;
pub mod supervision;
#[cfg(test)]
mod supervision_stress_tests;
#[cfg(test)]
mod suspension_oracle_tests;
#[cfg(test)]
mod suspension_spec_tests;
pub mod system;
mod system_from_config;
mod termination;
mod timer_wheel;
#[cfg(test)]
mod unstarted_push_timeout_tests;
#[cfg(test)]
mod unstarted_termination_tests;
pub(crate) mod uri;
#[cfg(test)]
mod watch_protocol_tests;
pub(crate) mod watching;

pub use actor_ref::ActorRef;
pub use address::Address;
pub use behavior::{UnbecomeError, WrongActorType};
pub use deploy::{Deploy, NO_DISPATCHER_GIVEN, NO_MAILBOX_GIVEN, RouterConfig, Scope};
pub use deployer::{Deployer, DeployerError};
pub use errors::{
    ActorError, AddressParseError, ChildError, ConfigurationError, ErrorClass, FromStringError,
    IllegalArgumentError, IllegalStateError, InvalidActorNameError, MalformedUrlError,
    NumberFormatError, RejectedExecution, UnsupportedOperationError,
};
pub use path::{
    ActorPath, actor_path_extractor, is_valid_path_element, relative_actor_path_elements,
    validate_path_element,
};
pub use system_from_config::CreateError;
pub use watching::WatchError;
