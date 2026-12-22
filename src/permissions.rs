use std::fmt;
use std::str::FromStr;

pub trait PermissionRequirement {
    const PERMISSION: Permission;
}

macro_rules! define_permissions {
	(
		$( $variant:ident => $name:literal ),* $(,)?
	) => {
		#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, utoipa::ToSchema)]
		#[serde(rename_all = "snake_case")]
		pub enum Permission {
			$(
				#[serde(rename = $name)]
				#[schema(rename = $name)]
				$variant,
			)*
		}

		impl serde::Serialize for Permission {
			fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
			where
				S: serde::Serializer,
			{
				serializer.serialize_str(self.as_str())
			}
		}

		impl<'de> serde::Deserialize<'de> for Permission {
			fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
			where
				D: serde::Deserializer<'de>,
			{
				let s = <&str>::deserialize(deserializer)?;
				Self::from_str(s).map_err(serde::de::Error::custom)
			}
		}

		impl Permission {
			pub const ALL: &'static [Self] = &[$( Self::$variant, )*];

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

		pub mod perms {
			use super::{Permission, PermissionRequirement};
			$(
				#[derive(Debug, Clone, Copy)]
				pub struct $variant;

				impl PermissionRequirement for $variant {
					const PERMISSION: Permission = Permission::$variant;
				}
			)*
		}
	};
}

define_permissions! {
    TtcoreSubmit => "ttcore:submit",
    TtcoreManage => "ttcore:manage",
    MusicView => "music:view",
    MusicCreate => "music:create",
}

#[derive(Debug, Clone)]
pub struct UnknownPermissionError(pub String);

impl fmt::Display for UnknownPermissionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unknown permission: {}", self.0)
    }
}

impl std::error::Error for UnknownPermissionError {}
