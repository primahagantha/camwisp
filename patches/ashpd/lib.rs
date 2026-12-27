//! GPUI 0.2 uses the retired url::Url spelling and Url::to_file_path.
//! Keep portal requests in upstream ashpd. Convert returned URIs at the boundary.
pub use upstream::{ActivationToken, Error, WindowIdentifier};
pub mod url {
    pub use upstream::Uri as Url;
}

pub mod desktop {
    pub use upstream::desktop::{open_uri, settings};

    pub mod file_chooser {
        use std::path::Path;
        use upstream::{desktop::file_chooser as portal, Error, WindowIdentifier};

        pub struct Selection(upstream::desktop::Request<portal::SelectedFiles>);
        pub struct Files(Vec<::url::Url>);
        impl Selection {
            pub fn response(&self) -> Result<Files, Error> {
                let response = self.0.response()?;
                Ok(Files(
                    response
                        .uris()
                        .iter()
                        .filter_map(|uri| ::url::Url::parse(uri.as_str()).ok())
                        .collect(),
                ))
            }
        }
        impl Files {
            pub fn uris(&self) -> &[::url::Url] {
                &self.0
            }
        }

        macro_rules! chooser {
            ($name:ident) => {
                #[derive(Default)]
                pub struct $name(portal::$name);
                impl $name {
                    pub fn identifier(self, window: Option<WindowIdentifier>) -> Self {
                        Self(self.0.identifier(window))
                    }
                    pub fn modal(self, value: bool) -> Self {
                        Self(self.0.modal(value))
                    }
                    pub fn title(self, value: &str) -> Self {
                        Self(self.0.title(value))
                    }
                    pub async fn send(self) -> Result<Selection, Error> {
                        self.0.send().await.map(Selection)
                    }
                }
            };
        }
        chooser!(OpenFileRequest);
        chooser!(SaveFileRequest);
        impl OpenFileRequest {
            pub fn accept_label(self, value: Option<&str>) -> Self {
                Self(self.0.accept_label(value))
            }
            pub fn multiple(self, value: bool) -> Self {
                Self(self.0.multiple(value))
            }
            pub fn directory(self, value: bool) -> Self {
                Self(self.0.directory(value))
            }
        }
        impl SaveFileRequest {
            pub fn current_folder(self, path: impl AsRef<Path>) -> Result<Self, Error> {
                self.0.current_folder::<&Path>(Some(path.as_ref())).map(Self)
            }
            pub fn current_name(self, name: &str) -> Self {
                Self(self.0.current_name(name))
            }
        }
    }
}
