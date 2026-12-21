use std::fmt;
use std::str::FromStr;

macro_rules! define_permissions {
    (
        $( $variant:ident => $name:literal ),* $(,)?
    ) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, utoipa::ToSchema)]
        pub enum Permission {
            $(
                #[serde(rename = $name)]
                $variant,
            )*
        }

        impl Permission {
            pub const ALL: &'static [Self] = &[
                $( Self::$variant, )*
            ];

            pub const fn as_str(self) -> &'static str {
                match self {
                    $( Self::$variant => $name, )*
                }
            }
        }

        impl fmt::Display for Permission {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl FromStr for Permission {
            type Err = UnknownPermissionError;

            fn from_str(s: &str) -> Result<Self, Self::Err> {
                match s {
                    $( $name => Ok(Self::$variant), )*
                    other => Err(UnknownPermissionError(other.to_owned())),
                }
            }
        }
    };
}

define_permissions! {
    TtcoreSubmit => "ttcore:submit",
    TtcoreManage => "ttcore:manage",
}

#[derive(Debug, Clone)]
pub struct UnknownPermissionError(pub String);

impl fmt::Display for UnknownPermissionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown permission: {}", self.0)
    }
}

impl std::error::Error for UnknownPermissionError {}
