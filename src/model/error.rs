use serde::Serialize;

pub type Result<T> = core::result::Result<T, Error>;

#[derive(Debug, Clone, Serialize, strum_macros::AsRefStr)]
#[serde(tag = "type", content = "data")]
pub enum Error {
    /// The row with this id does not exist (`sqlx::Error::RowNotFound`).
    NotFound {
        id: String,
    },

    // -- Ticket
    TicketCreateFail {
        msg: String,
    },
    TicketGetByIdFail {
        id: String,
        msg: String,
    },
    TicketListFail {
        msg: String,
    },
    TicketDeleteFail {
        id: String,
        msg: String,
    },

    // -- User
    UserPasswordHashFail {
        msg: String,
    },
    /// `username` is already taken (unique violation on insert).
    UserAlreadyExists {
        username: String,
    },
    UserCreateFail {
        msg: String,
    },
    UserGetByIdFail {
        id: String,
        msg: String,
    },
    UserGetByUsernameFail {
        username: String,
        msg: String,
    },
    UserListFail {
        msg: String,
    },
    UserDeleteFail {
        id: String,
        msg: String,
    },
}

// region:    --- Error Boilerplate

impl core::fmt::Display for Error {
    fn fmt(&self, fmt: &mut core::fmt::Formatter) -> core::result::Result<(), core::fmt::Error> {
        write!(fmt, "{self:?}")
    }
}

impl std::error::Error for Error {}

// endregion: --- Error Boilerplate
