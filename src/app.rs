// SPDX-License-Identifier: GPL-3.0-only

use crate::config::Config;
use crate::fl;
use crate::icons;
use cosmic::app::{Core, Task};
use cosmic::cosmic_config::{self, CosmicConfigEntry};
use cosmic::iced::futures::channel::mpsc::Sender;
use cosmic::iced::{Alignment, Length, Subscription, stream};
use cosmic::widget::{
    self, ContextDrawer, RcElementWrapper, about::About, icon, list_column, menu, nav_bar, row,
    settings,
};
use cosmic::{Application, ApplicationExt, Apply, Element, theme};
use etc_os_release::OsRelease;
use futures_util::SinkExt;
use itertools::Itertools;
use log::{error, warn};
use std::{collections::HashMap, fs, path::PathBuf, str::FromStr};

const REPOSITORY: &str = "https://cosmic-orbit.edfloreshz.dev/sungsphinx/cosmic-ext-examine";

pub struct AppModel {
    core: Core,
    about: About,
    context_page: ContextPage,
    nav: nav_bar::Model,
    key_binds: HashMap<menu::KeyBind, MenuAction>,
    config: Config,
    flatpak: bool,
    lscpu: Option<String>,
    lscpu_success: bool,
    lspci: Option<String>,
    lspci_success: bool,
    lsusb: Option<String>,
    lsusb_success: bool,
    osrelease: Option<OsRelease>,
    osrelease_error: Option<String>,
    dialog_last_shown: Option<Page>,
}

pub struct DialogInfo {
    title: String,
    icon: widget::icon::Named,
    body: String,
    debug_info: bool,
}

#[derive(Debug, Clone)]
pub enum Message {
    LaunchUrl(String),
    SubscriptionChannel,
    ToggleContextPage(ContextPage),
    ToggleContextDrawer,
    UpdateConfig(Config),
    DismissDialog,
}

impl Application for AppModel {
    type Executor = cosmic::executor::Default;

    type Flags = ();

    type Message = Message;

    const APP_ID: &'static str = "io.github.cosmic_utils.Examine";

    fn core(&self) -> &Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut Core {
        &mut self.core
    }

    fn init(core: Core, _flags: Self::Flags) -> (Self, Task<Self::Message>) {
        let mut nav = nav_bar::Model::default();

        let mut tasks = vec![];

        let flatpak = PathBuf::from("/.flatpak-info").exists();

        let about = About::default()
            .name(fl!("app-title"))
            .icon(icon::from_name(Self::APP_ID))
            .author("Dexter Reed")
            .version(env!("CARGO_PKG_VERSION"))
            .license("GPL-3.0-only")
            .links([
                (fl!("support"), format!("{REPOSITORY}/issues").as_str()),
                (fl!("repository"), REPOSITORY.into()),
            ])
            .developers([
                ("Dexter Reed", "dreed4470@proton.me"),
                ("Aaron Honeycutt", "aaronhoneycutt@protonmail.com"),
                ("Eduardo Flores", "edfloreshz@gmail.com"),
            ])
            .translators([
                ("David Carvalho (GitHub: carvalhods)", ""),
                ("Dymkom", ""),
                ("Feike (GitHub: phoekjelle)", ""),
                ("ligenix", ""),
                ("lorduskordus", ""),
                ("Luna Jernberg (GitHub: bittin)", "droidbittin@gmail.com"),
                ("Matei Pralea (GitHub: mateipralea)", ""),
                ("therealmate", ""),
                ("twlvnn", ""),
                ("VandaLHJ", ""),
            ]);

        nav.insert()
            .text(fl!("distribution"))
            .data::<Page>(Page::Distribution)
            .icon(icon::from_name("applications-system-symbolic"))
            .activate();

        nav.insert()
            .text(fl!("processor"))
            .data::<Page>(Page::Processor)
            .icon(icon::from_name("system-run-symbolic"));

        nav.insert()
            .text(fl!("pci-devices"))
            .data::<Page>(Page::PCIs)
            .icon(icon::from_name("drive-harddisk-usb-symbolic"));

        nav.insert()
            .text(fl!("usb-devices"))
            .data::<Page>(Page::USBs)
            .icon(icon::from_name("media-removable-symbolic"));

        let mut app = AppModel {
            core,
            about,
            context_page: ContextPage::default(),
            nav,
            key_binds: HashMap::new(),
            config: cosmic_config::Config::new(Self::APP_ID, Config::VERSION)
                .map(|context| match Config::get_entry(&context) {
                    Ok(config) => config,
                    Err((_errors, config)) => config,
                })
                .unwrap_or_default(),
            flatpak: flatpak,
            lscpu: None,
            lscpu_success: true,
            lspci: None,
            lspci_success: true,
            lsusb: None,
            lsusb_success: true,
            osrelease: None,
            osrelease_error: None,
            dialog_last_shown: None,
        };

        let lscpu_cmd = std::process::Command::new("lscpu").output();
        if lscpu_cmd.is_ok() {
            app.lscpu = Some(String::from_utf8(lscpu_cmd.unwrap().stdout).unwrap());
        } else if let Err(e) = lscpu_cmd {
            app.lscpu = Some(e.to_string());
            app.lscpu_success = false;
            error!("lscpu command failed: {}", e);
        }

        let lspci_cmd = std::process::Command::new("lspci").output();
        if lspci_cmd.is_ok() {
            app.lspci = Some(String::from_utf8(lspci_cmd.unwrap().stdout).unwrap());
        } else if let Err(e) = lspci_cmd {
            app.lspci = Some(e.to_string());
            app.lspci_success = false;
            error!("lspci command failed: {}", e);
        }

        let lsusb_cmd = std::process::Command::new("lsusb").output();
        if lsusb_cmd.is_ok() {
            app.lsusb = Some(String::from_utf8(lsusb_cmd.unwrap().stdout).unwrap());
        } else if let Err(e) = lsusb_cmd {
            app.lsusb = Some(e.to_string());
            app.lsusb_success = false;
            error!("lsusb command failed: {}", e);
        }

        app.osrelease = if flatpak {
            match &fs::read_to_string("/run/host/os-release") {
                Ok(fs_string) => Some(OsRelease::from_str(fs_string).unwrap()),
                Err(err) => {
                    app.osrelease_error = Some(err.to_string());
                    None
                }
            }
        } else {
            match OsRelease::open() {
                Ok(osrelease) => Some(osrelease),
                Err(err) => {
                    app.osrelease_error = Some(err.to_string());
                    None
                }
            }
        };

        if app.osrelease.is_none() {
            error!(
                "failed to fetch os-release information (flatpak: {}): {}",
                flatpak,
                app.osrelease_error.as_ref().unwrap()
            )
        };

        tasks.push(app.update_title());

        (app, Task::batch(tasks))
    }

    fn dialog(&self) -> Option<Element<'_, Self::Message>> {
        let nav_page = self.nav.data::<Page>(self.nav.active());

        if nav_page.is_some()
            && let Some(dialog_last_shown) = Some(self.dialog_last_shown)
            && Some(*nav_page.unwrap()) == dialog_last_shown
        {
            return None;
        }

        let mut dialog_info = DialogInfo {
            title: fl!("error"),
            icon: widget::icon::from_name("dialog-error").size(64),
            body: fl!("not-provided"),
            debug_info: true,
        };

        match nav_page {
            Some(Page::Distribution) if self.osrelease.is_none() => {
                dialog_info.body = format!(
                    "Failed to obtain os-release information:\n{}",
                    self.osrelease_error.as_ref().unwrap()
                )
            }
            Some(Page::Processor) if !self.lscpu_success => {
                if let Some(lscpu) = self.lscpu.as_ref() {
                    dialog_info.body = format!("lscpu:\n{}", lscpu)
                }
            }
            Some(Page::PCIs) if !self.lspci_success => {
                if let Some(lspci) = self.lspci.as_ref() {
                    dialog_info.body = format!("lspci:\n{}", lspci)
                }
            }
            Some(Page::USBs) if !self.lsusb_success => {
                if let Some(lsusb) = self.lsusb.as_ref() {
                    dialog_info.body = format!("lsusb:\n{}", lsusb)
                }
            }
            _ => return None,
        }

        dialog_info.body = if dialog_info.debug_info {
            format!(
                "{body} \n\nFlatpak: {flatpak}\nVersion: {version}",
                body = dialog_info.body,
                flatpak = self.flatpak,
                version = env!("CARGO_PKG_VERSION")
            )
        } else {
            dialog_info.body
        };

        return Some(
            widget::dialog()
                .title(dialog_info.title)
                .icon(dialog_info.icon)
                .body(dialog_info.body)
                .primary_action(
                    widget::button::standard(fl!("dismiss")).on_press(Message::DismissDialog),
                )
                .into(),
        );
    }

    fn header_start(&self) -> Vec<Element<'_, Self::Message>> {
        let menu_bar = menu::bar(vec![menu::Tree::with_children(
            RcElementWrapper::new(menu::root(fl!("view")).into()),
            menu::items(
                &self.key_binds,
                vec![menu::Item::Button(
                    fl!("about"),
                    Some(icons::get_handle("info-outline-symbolic", 14)),
                    MenuAction::About,
                )],
            ),
        )]);

        vec![menu_bar.into()]
    }

    fn nav_model(&self) -> Option<&nav_bar::Model> {
        Some(&self.nav)
    }

    fn context_drawer(&self) -> ContextDrawer<'_, Self::Message> {
        match self.context_page {
            ContextPage::About => widget::context_drawer(
                widget::about(&self.about, |url| Message::LaunchUrl(url.to_string())),
                Message::ToggleContextDrawer,
            ),
        }
    }

    fn view(&self) -> Element<'_, Self::Message> {
        let page = self.nav.data::<Page>(self.nav.active());
        let spacing = theme::active().cosmic().spacing;
        let view_padding = [
            spacing.space_none,
            spacing.space_s,
            spacing.space_xxs,
            spacing.space_s,
        ];

        let content: Element<Self::Message> = match page {
            Some(Page::Distribution) => {
                let mut list = widget::settings::section();
                let osrelease = if self.osrelease.is_some() {
                    self.osrelease.as_ref().unwrap()
                } else {
                    return self.error_page_widget();
                };

                list = list.add(settings::flex_item(
                    fl!("pretty-name"),
                    widget::text::body(osrelease.pretty_name().to_string()),
                ));
                list = list.add(settings::flex_item(
                    fl!("name"),
                    widget::text::body(osrelease.name().to_string()),
                ));
                list = list.add_maybe(osrelease.version().map(|version| {
                    settings::flex_item(fl!("version"), widget::text::body(version.to_string()))
                }));
                list = list.add_maybe(osrelease.version_id().map(|id| {
                    settings::flex_item(fl!("version-id"), widget::text::body(id.to_string()))
                }));
                list = list.add(settings::item(
                    fl!("id"),
                    widget::text::body(osrelease.id().to_string()),
                ));
                list = list.add_maybe(osrelease.id_like().map(|mut like| {
                    settings::flex_item(fl!("id-like"), widget::text::body(like.join(", ")))
                }));

                if let Some(codename) = osrelease.version_codename()
                    && !codename.to_string().is_empty()
                {
                    list = list.add(settings::flex_item(
                        fl!("version-codename"),
                        widget::text::body(codename.to_string()),
                    ));
                }

                list = list.add_maybe(osrelease.build_id().map(|build_id| {
                    settings::flex_item(fl!("build-id"), widget::text::body(build_id))
                }));
                list = list.add_maybe(osrelease.image_id().map(|image_id| {
                    settings::flex_item(fl!("image-id"), widget::text::body(image_id))
                }));
                list = list.add_maybe(osrelease.image_version().map(|image_version| {
                    settings::flex_item(fl!("image-version"), widget::text::body(image_version))
                }));
                list = list.add_maybe(osrelease.vendor_name().map(|vendor_name| {
                    settings::flex_item(fl!("vendor-name"), widget::text::body(vendor_name))
                }));
                list = list.add_maybe(osrelease.ansi_color().map(|ansi_color| {
                    settings::flex_item(fl!("ansi-color"), widget::text::body(ansi_color))
                }));
                list = list.add_maybe(osrelease.logo().map(|logo| {
                    settings::flex_item(
                        fl!("logo"),
                        row::with_capacity(2)
                            .push(icon::from_name(logo.to_string()))
                            .push(widget::text::body(logo.to_string()))
                            .align_y(Alignment::Center)
                            .spacing(spacing.space_xxxs),
                    )
                }));
                list = list.add_maybe(osrelease.cpe_name().map(|cpe_name| {
                    settings::flex_item(fl!("cpe-name"), widget::text::body(cpe_name))
                }));

                list = list.add_maybe(osrelease.home_url().unwrap().map(|home_url| {
                    settings::flex_item(
                        fl!("home-url"),
                        widget::button::link(home_url.to_string())
                            .on_press(Message::LaunchUrl(home_url.to_string())),
                    )
                    .align_items(Alignment::Center)
                }));
                list = list.add_maybe(osrelease.vendor_url().unwrap().map(|vendor_url| {
                    settings::flex_item(
                        fl!("vendor-url"),
                        widget::button::link(vendor_url.to_string())
                            .on_press(Message::LaunchUrl(vendor_url.to_string())),
                    )
                    .align_items(Alignment::Center)
                }));
                list = list.add_maybe(osrelease.documentation_url().unwrap().map(
                    |documentation_url| {
                        settings::flex_item(
                            fl!("doc-url"),
                            widget::button::link(documentation_url.to_string())
                                .on_press(Message::LaunchUrl(documentation_url.to_string())),
                        )
                        .align_items(Alignment::Center)
                    },
                ));
                list = list.add_maybe(osrelease.support_url().unwrap().map(|support_url| {
                    settings::flex_item(
                        fl!("support-url"),
                        widget::button::link(support_url.to_string())
                            .on_press(Message::LaunchUrl(support_url.to_string())),
                    )
                    .align_items(Alignment::Center)
                }));
                list = list.add_maybe(osrelease.bug_report_url().unwrap().map(|bug_report_url| {
                    settings::flex_item(
                        fl!("bug-report-url"),
                        widget::button::link(bug_report_url.to_string())
                            .on_press(Message::LaunchUrl(bug_report_url.to_string())),
                    )
                    .align_items(Alignment::Center)
                }));
                list = list.add_maybe(osrelease.privacy_policy_url().unwrap().map(
                    |privacy_policy_url| {
                        settings::flex_item(
                            fl!("privacy-policy-url"),
                            widget::button::link(privacy_policy_url.to_string())
                                .on_press(Message::LaunchUrl(privacy_policy_url.to_string())),
                        )
                        .align_items(Alignment::Center)
                    },
                ));

                list = list.add_maybe(osrelease.support_end().unwrap_or_default().take().map(
                    |support_end| {
                        settings::flex_item(
                            fl!("support-end"),
                            widget::text::body(support_end.to_string()),
                        )
                    },
                ));
                list = list.add_maybe(osrelease.variant().map(|variant| {
                    settings::flex_item(fl!("variant"), widget::text::body(variant))
                }));
                list = list.add_maybe(osrelease.variant_id().map(|variant_id| {
                    settings::flex_item(fl!("variant-id"), widget::text::body(variant_id))
                }));
                list = list.add_maybe(osrelease.default_hostname().map(|default_hostname| {
                    settings::flex_item(
                        fl!("default-hostname"),
                        widget::text::body(default_hostname),
                    )
                }));
                list = list.add_maybe(osrelease.architecture().map(|architecture| {
                    settings::flex_item(fl!("arch"), widget::text::body(architecture))
                }));
                list = list.add_maybe(osrelease.sysext_level().map(|sysext_level| {
                    settings::flex_item("SYSEXT_LEVEL", widget::text::body(sysext_level))
                }));
                list = list.add_maybe(osrelease.sysext_scope().map(|mut sysext_scope| {
                    settings::flex_item("SYSEXT_SCOPE", widget::text::body(sysext_scope.join(", ")))
                }));
                list = list.add_maybe(osrelease.confext_level().map(|confext_level| {
                    settings::flex_item("CONFEXT_LEVEL", widget::text::body(confext_level))
                }));
                list = list.add_maybe(osrelease.confext_scope().map(|mut confext_level| {
                    settings::flex_item(
                        "CONFEXT_SCOPE",
                        widget::text::body(confext_level.join(", ")),
                    )
                }));
                list = list.add_maybe(osrelease.portable_prefixes().map(|mut prefixes| {
                    settings::flex_item(
                        fl!("portable-prefixes"),
                        widget::text::body(prefixes.join(", ")),
                    )
                }));

                widget::column::with_capacity(2)
                    .spacing(spacing.space_xxs)
                    .padding(view_padding)
                    .push(list)
                    .apply(widget::container)
                    .height(Length::Shrink)
                    .apply(widget::scrollable)
                    .height(Length::Fill)
                    .into()
            }

            Some(Page::Processor) => {
                if let Some(lscpu) = &self.lscpu
                    && self.lscpu_success
                {
                    let lscpu = lscpu
                        .lines()
                        .map(|line: &str| {
                            let (prefix, suffix) = line.split_once(':').unwrap();
                            settings::flex_item(prefix, widget::text::body(suffix.trim()))
                                .align_items(Alignment::Center)
                                .into()
                        })
                        .collect::<Vec<Element<Message>>>();

                    let mut section = list_column();
                    for item in lscpu {
                        section = section.add(item);
                    }
                    return section
                        .apply(widget::container)
                        .padding(view_padding)
                        .apply(widget::scrollable)
                        .into();
                } else {
                    return self.error_page_widget();
                }
            }

            Some(Page::PCIs) => {
                if let Some(lspci) = &self.lspci
                    && self.lspci_success
                {
                    let lspci = lspci
                        .lines()
                        .map(|line: &str| {
                            let (prefix, suffix) = line.split_once(": ").unwrap();
                            settings::flex_item(suffix, widget::text::body(prefix))
                                .align_items(Alignment::Center)
                                .into()
                        })
                        .collect::<Vec<Element<Message>>>();

                    let mut section = list_column();
                    for item in lspci {
                        section = section.add(item);
                    }
                    return section
                        .apply(widget::container)
                        .padding(view_padding)
                        .apply(widget::scrollable)
                        .into();
                } else {
                    return self.error_page_widget();
                }
            }

            Some(Page::USBs) => {
                if let Some(lsusb) = &self.lsusb
                    && self.lsusb_success
                {
                    let lsusb = lsusb
                        .lines()
                        .map(|line: &str| {
                            let (prefix, suffix) = line.split_once(": ").unwrap();
                            settings::flex_item(suffix, widget::text::body(prefix))
                                .align_items(Alignment::Center)
                                .into()
                        })
                        .collect::<Vec<Element<Message>>>();

                    let mut section = list_column();
                    for item in lsusb {
                        section = section.add(item);
                    }
                    return section
                        .apply(widget::container)
                        .padding(view_padding)
                        .apply(widget::scrollable)
                        .into();
                } else {
                    return self.error_page_widget();
                }
            }

            _ => widget::container(widget::text::title1(fl!("no-page")))
                .width(Length::Fill)
                .height(Length::Fill)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .into(),
        };

        widget::container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn subscription(&self) -> Subscription<Self::Message> {
        struct MySubscription;

        Subscription::batch(vec![
            Subscription::run_with(std::any::TypeId::of::<MySubscription>(), |_| {
                stream::channel(4, move |mut channel: Sender<Message>| async move {
                    _ = channel.send(Message::SubscriptionChannel).await;

                    futures_util::future::pending().await
                })
            }),
            self.core()
                .watch_config::<Config>(Self::APP_ID)
                .map(|update| Message::UpdateConfig(update.config)),
        ])
    }

    fn update(&mut self, message: Self::Message) -> Task<Self::Message> {
        let tasks = vec![];
        match message {
            Message::LaunchUrl(url) => match open::that_detached(&url) {
                Ok(()) => {}
                Err(err) => {
                    warn!("failed to open {:?}: {}", url, err);
                }
            },

            Message::SubscriptionChannel => {
                // For example purposes only.
            }

            Message::ToggleContextPage(context_page) => {
                if self.context_page == context_page {
                    self.core.toggle_show_context();
                } else {
                    self.context_page = context_page;
                    self.core.set_show_context(true);
                }
            }

            Message::ToggleContextDrawer => {
                self.core.toggle_show_context();
            }

            Message::UpdateConfig(config) => {
                self.config = config;
            }

            Message::DismissDialog => {
                if let Some(page) = Some(*self.nav.data::<Page>(self.nav.active()).unwrap()) {
                    self.dialog_last_shown = Some(page);
                }
            }
        }
        Task::batch(tasks)
    }

    fn on_nav_select(&mut self, id: nav_bar::Id) -> Task<Self::Message> {
        self.nav.activate(id);
        self.update_title()
    }
}

impl AppModel {
    /// Updates the header and window titles.
    pub fn update_title(&mut self) -> Task<Message> {
        let mut window_title = fl!("app-title");

        if let Some(page) = self.nav.text(self.nav.active()) {
            window_title.push_str(" — ");
            window_title.push_str(page);
        }

        if let Some(window_id) = self.core.main_window_id() {
            self.set_window_title(window_title.to_string(), window_id)
        } else {
            Task::none()
        }
    }

    pub fn error_page_widget(&self) -> Element<'_, Message> {
        widget::container(widget::text::title2(fl!("error")))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .into()
    }
}

/// The page to display in the application.
#[derive(Copy, Clone, Eq, PartialEq)]
pub enum Page {
    // Home,
    Distribution,
    Processor,
    PCIs,
    USBs,
}

/// The context page to display in the context drawer.
#[derive(Copy, Clone, Debug, Default, Eq, PartialEq)]
pub enum ContextPage {
    #[default]
    About,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MenuAction {
    About,
}

impl menu::action::MenuAction for MenuAction {
    type Message = Message;

    fn message(&self) -> Self::Message {
        match self {
            MenuAction::About => Message::ToggleContextPage(ContextPage::About),
        }
    }
}
