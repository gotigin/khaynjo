// View on demand (owner plan 2026-12-21, step 10): in the Restore from
// Khaynjo Cloud panel the owner can pick "View only" and look at a shop
// without bringing it to this device: the day's takings and bills, one bill,
// the items with their stock. Each screen asks the cloud for only what it
// shows (`kumkaj_khaynjo::cloud_view`); nothing is written anywhere.


#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum ViewScreen {
    #[default]
    Sales,
    Items,
}

/// The shop being viewed and what its screen shows.
#[derive(Default)]
struct Viewing {
    shop: cloud_api::CloudShop,
    about: Option<cloud_view::ViewShop>,
    screen: ViewScreen,
    day: Option<chrono::NaiveDate>,
    sales: Option<cloud_view::ViewSales>,
    items: Option<cloud_view::ViewItems>,
    bill: Option<cloud_view::ViewBill>,
    /// A read is on its way.
    busy: bool,
    /// Bumped by each read: an older answer is dropped.
    asked: u64,
}

enum ViewAnswer {
    Day(Option<cloud_view::ViewShop>, cloud_view::ViewSales),
    Items(Option<cloud_view::ViewShop>, cloud_view::ViewItems),
    Bill(cloud_view::ViewBill),
}

enum ViewAsk {
    Day(chrono::NaiveDate),
    Items,
    Bill(String),
}

/// Read one screen on a worker; the answer comes back by Signal.
fn cloud_view_job(
    generation: u64,
    asked: u64,
    session: cloud_auth::AuthSession,
    books_id: String,
    need_shop: bool,
    ask: ViewAsk,
) {
    let _ = std::thread::Builder::new()
        .name("khaynjo-cloud-view".into())
        .spawn(move || {
            let result = (|| -> Result<ViewAnswer, String> {
                let about = if need_shop {
                    Some(cloud_view::fetch_shop(&session, &books_id)?)
                } else {
                    None
                };
                Ok(match ask {
                    ViewAsk::Day(day) => ViewAnswer::Day(about, cloud_view::fetch_day(&session, &books_id, day)?),
                    ViewAsk::Items => ViewAnswer::Items(about, cloud_view::fetch_items(&session, &books_id)?),
                    ViewAsk::Bill(id) => ViewAnswer::Bill(cloud_view::fetch_bill(&session, &books_id, &id)?),
                })
            })();
            *cloud_restore_once().lock().unwrap() = Some((generation, CloudRestoreAnswer::View(asked, result)));
            makepad_widgets::makepad_platform::thread::SignalToUI::set_ui_signal();
        });
}

/// One row per bill of the day being viewed.
#[derive(Script, ScriptHook, Widget)]
struct CloudBillList {
    #[deref]
    view: View,
}

fn cloud_view_bill_rows() -> Vec<String> {
    let ui = cloud_restore_ui().lock().unwrap();
    let Some(v) = ui.viewing.as_ref() else {
        return Vec::new();
    };
    let (Some(about), Some(sales)) = (v.about.as_ref(), v.sales.as_ref()) else {
        return Vec::new();
    };
    let st = app_state().lock().unwrap();
    cloud_view::bill_rows(about, sales, &|key| st.t(key))
}

impl Widget for CloudBillList {
    fn draw_walk(&mut self, cx: &mut Cx2d, scope: &mut Scope, walk: Walk) -> DrawStep {
        let lines = cloud_view_bill_rows();
        let row = *locale_row_height().lock().unwrap();
        let n = lines.len();
        let walk = Walk {
            height: Size::Fixed(list_content_height(n, row, 0.0)),
            ..walk
        };
        let mut measured_row = 0.0;
        while let Some(step) = self.view.draw_walk(cx, scope, walk).step() {
            if let Some(mut list) = step.as_portal_list().borrow_mut() {
                list.set_item_range(cx, 0, n);
                let mut drew = 0usize;
                while let Some(item_id) = list.next_visible_item(cx) {
                    let Some(line) = lines.get(item_id) else {
                        continue;
                    };
                    let item = list.item(cx, item_id, id!(Item));
                    item.button(cx, ids!(pick)).set_text(cx, &plain_display_text(line));
                    item.draw_all_unscoped(cx);
                    drew += 1;
                }
                if drew > 0 {
                    let extent = list.drawn_range_extent();
                    if extent > 1.0 {
                        measured_row = extent / drew as f64;
                    }
                }
            }
        }
        remember_content_row(cx, &mut self.view, locale_row_height(), row, measured_row);
        DrawStep::done()
    }

    fn handle_event(&mut self, cx: &mut Cx, event: &Event, scope: &mut Scope) {
        if page_owns_scroll(event) {
            return;
        }
        self.view.handle_event(cx, event, scope);
    }
}

impl App {
    fn paint_cloud_view_texts(&mut self, cx: &mut Cx, s: &dyn Fn(&str) -> String) {
        for (path, key) in [
            (ids!(cloud_mode_restore), "cloud_mode_restore"),
            (ids!(cloud_mode_restore_on), "cloud_mode_restore"),
            (ids!(cloud_mode_view), "cloud_mode_view"),
            (ids!(cloud_mode_view_on), "cloud_mode_view"),
            (ids!(cloud_view_sales), "sales"),
            (ids!(cloud_view_items), "cloud_view_items_btn"),
            (ids!(cloud_view_prev), "cloud_view_prev"),
            (ids!(cloud_view_next), "cloud_view_next"),
            (ids!(cloud_view_shops), "cloud_view_shops_btn"),
        ] {
            self.ui.button(cx, path).set_text(cx, &s(key));
        }
        self.ui
            .widget(cx, ids!(cloud_view_help))
            .set_text(cx, &plain_display_text(&s("cloud_view_help")));
        self.ui
            .text_input(cx, ids!(cloud_view_day))
            .set_empty_text(cx, s("cloud_view_day_ph"));
    }

    /// The view part of the panel: the Restore / View choice above the
    /// list, or the shop being viewed in place of the list.
    fn paint_cloud_view(&mut self, cx: &mut Cx, show_list: bool) {
        let (view_mode, viewing) = {
            let ui = cloud_restore_ui().lock().unwrap();
            (ui.view_mode, ui.viewing.is_some())
        };
        self.ui.view(cx, ids!(cloud_mode_row)).set_visible(cx, show_list);
        self.ui.button(cx, ids!(cloud_mode_restore)).set_visible(cx, view_mode);
        self.ui.button(cx, ids!(cloud_mode_restore_on)).set_visible(cx, !view_mode);
        self.ui.button(cx, ids!(cloud_mode_view)).set_visible(cx, !view_mode);
        self.ui.button(cx, ids!(cloud_mode_view_on)).set_visible(cx, view_mode);
        self.ui
            .widget(cx, ids!(cloud_view_help))
            .set_visible(cx, show_list && view_mode);
        self.ui.view(cx, ids!(cloud_view_box)).set_visible(cx, viewing);
        if !viewing {
            return;
        }
        // Built from the app state's words: only when it is free.
        let Ok(st) = app_state().try_lock() else {
            return;
        };
        let t = |key: &str| st.t(key);
        let ui = cloud_restore_ui().lock().unwrap();
        let Some(v) = ui.viewing.as_ref() else {
            return;
        };
        let name = v
            .about
            .as_ref()
            .map(|a| a.title())
            .filter(|n| !n.trim().is_empty())
            .or_else(|| v.shop.display_name.clone())
            .unwrap_or_else(|| v.shop.books_id.chars().take(8).collect());
        let title = t("cloud_view_title").replace("{shop}", &name);
        let body = if v.busy {
            t(cloud_view::MSG_READING_KEY)
        } else {
            match (v.screen, v.about.as_ref()) {
                (ViewScreen::Sales, Some(about)) => v
                    .sales
                    .as_ref()
                    .map(|sales| cloud_view::sales_text(about, sales, &t))
                    .unwrap_or_default(),
                (ViewScreen::Items, Some(about)) => v
                    .items
                    .as_ref()
                    .map(|items| cloud_view::items_text(about, items, &t))
                    .unwrap_or_default(),
                _ => String::new(),
            }
        };
        let bill = match (v.bill.as_ref(), v.about.as_ref()) {
            (Some(bill), Some(about)) if v.screen == ViewScreen::Sales => Some(cloud_view::bill_text(about, bill, &t)),
            _ => None,
        };
        let sales_screen = v.screen == ViewScreen::Sales;
        let has_bills = sales_screen && !v.busy && v.sales.as_ref().is_some_and(|s| !s.list.is_empty());
        drop(ui);
        drop(st);
        self.ui.widget(cx, ids!(cloud_view_title)).set_text(cx, &plain_display_text(&title));
        self.ui.widget(cx, ids!(cloud_view_body)).set_text(cx, &plain_display_text(&body));
        self.ui.view(cx, ids!(cloud_view_day_row)).set_visible(cx, sales_screen);
        self.ui.widget(cx, ids!(cloud_view_bills)).set_visible(cx, has_bills);
        self.ui.widget(cx, ids!(cloud_view_bills)).redraw(cx);
        self.ui.widget(cx, ids!(cloud_view_bill)).set_visible(cx, bill.is_some());
        self.ui
            .widget(cx, ids!(cloud_view_bill))
            .set_text(cx, &plain_display_text(&bill.unwrap_or_default()));
    }

    /// Ask the cloud for one screen of the shop being viewed.
    fn ask_cloud_view(&mut self, cx: &mut Cx, ask: ViewAsk) {
        let job = {
            let mut ui = cloud_restore_ui().lock().unwrap();
            let generation = ui.generation;
            let session = ui.signed_in.as_ref().map(|(session, _)| session.clone());
            let Some(v) = ui.viewing.as_mut() else {
                return;
            };
            let Some(session) = session else {
                return;
            };
            v.asked += 1;
            v.busy = true;
            match &ask {
                ViewAsk::Day(day) => {
                    v.screen = ViewScreen::Sales;
                    v.day = Some(*day);
                    v.bill = None;
                }
                ViewAsk::Items => v.screen = ViewScreen::Items,
                ViewAsk::Bill(_) => {}
            }
            (generation, v.asked, session, v.shop.books_id.clone(), v.about.is_none())
        };
        let (generation, asked, session, books_id, need_shop) = job;
        cloud_view_job(generation, asked, session, books_id, need_shop, ask);
        self.paint_cloud_restore(cx);
    }

    /// A shop was picked while "View only" is on.
    fn start_cloud_view(&mut self, cx: &mut Cx, item_id: usize) {
        {
            let mut ui = cloud_restore_ui().lock().unwrap();
            let Some(shop) = ui.shops.get(item_id).cloned() else {
                return;
            };
            ui.viewing = Some(Viewing {
                shop,
                ..Viewing::default()
            });
        }
        let today = chrono::Local::now().date_naive();
        self.ui
            .text_input(cx, ids!(cloud_view_day))
            .set_text(cx, &today.format("%Y-%m-%d").to_string());
        self.ask_cloud_view(cx, ViewAsk::Day(today));
    }

    fn viewed_day(&self) -> chrono::NaiveDate {
        cloud_restore_ui()
            .lock()
            .unwrap()
            .viewing
            .as_ref()
            .and_then(|v| v.day)
            .unwrap_or_else(|| chrono::Local::now().date_naive())
    }

    fn show_cloud_view_day(&mut self, cx: &mut Cx, day: chrono::NaiveDate) {
        self.ui
            .text_input(cx, ids!(cloud_view_day))
            .set_text(cx, &day.format("%Y-%m-%d").to_string());
        self.ask_cloud_view(cx, ViewAsk::Day(day));
    }

    fn handle_cloud_view_actions(&mut self, cx: &mut Cx, actions: &Actions) {
        let viewing = {
            let ui = cloud_restore_ui().lock().unwrap();
            ui.viewing.is_some()
        };
        if !viewing {
            for (path, view_mode) in [(ids!(cloud_mode_restore), false), (ids!(cloud_mode_view), true)] {
                if self.ui.button(cx, path).clicked(actions) {
                    cloud_restore_ui().lock().unwrap().view_mode = view_mode;
                    self.paint_cloud_restore(cx);
                }
            }
            return;
        }
        if self.ui.button(cx, ids!(cloud_view_shops)).clicked(actions) {
            cloud_restore_ui().lock().unwrap().viewing = None;
            self.paint_cloud_restore(cx);
            return;
        }
        if self.ui.button(cx, ids!(cloud_view_items)).clicked(actions) {
            self.ask_cloud_view(cx, ViewAsk::Items);
        }
        if self.ui.button(cx, ids!(cloud_view_sales)).clicked(actions) {
            let day = self.viewed_day();
            self.show_cloud_view_day(cx, day);
        }
        for (path, step) in [(ids!(cloud_view_prev), -1i64), (ids!(cloud_view_next), 1)] {
            if self.ui.button(cx, path).clicked(actions) {
                let day = self.viewed_day() + chrono::Duration::days(step);
                self.show_cloud_view_day(cx, day);
            }
        }
        if self.ui.text_input(cx, ids!(cloud_view_day)).returned(actions).is_some() {
            let typed = self.ui.text_input(cx, ids!(cloud_view_day)).text();
            match cloud_view::parse_day(&typed) {
                Some(day) => self.show_cloud_view_day(cx, day),
                None => self.set_status(cx, cloud_view::MSG_BAD_DAY),
            }
        }
        let picked = {
            let widget = self.ui.widget(cx, ids!(cloud_view_bills));
            let list = widget.portal_list(cx, ids!(list));
            list.items_with_actions(actions)
                .into_iter()
                .find(|(_, item)| item.button(cx, ids!(pick)).clicked(actions))
                .map(|(item_id, _)| item_id)
        };
        if let Some(item_id) = picked {
            let id = {
                let ui = cloud_restore_ui().lock().unwrap();
                ui.viewing
                    .as_ref()
                    .and_then(|v| v.sales.as_ref())
                    .and_then(|s| s.list.get(item_id))
                    .map(|b| b.id.clone())
            };
            if let Some(id) = id {
                self.ask_cloud_view(cx, ViewAsk::Bill(id));
            }
        }
    }

    /// A screen came back from the cloud.
    fn take_cloud_view_answer(&mut self, cx: &mut Cx, asked: u64, result: Result<ViewAnswer, String>) {
        let said = {
            let mut ui = cloud_restore_ui().lock().unwrap();
            let Some(v) = ui.viewing.as_mut() else {
                return;
            };
            if v.asked != asked {
                return;
            }
            v.busy = false;
            match result {
                Ok(ViewAnswer::Day(about, sales)) => {
                    if about.is_some() {
                        v.about = about;
                    }
                    v.sales = Some(sales);
                    None
                }
                Ok(ViewAnswer::Items(about, items)) => {
                    if about.is_some() {
                        v.about = about;
                    }
                    v.items = Some(items);
                    None
                }
                Ok(ViewAnswer::Bill(bill)) => {
                    v.bill = Some(bill);
                    None
                }
                Err(e) => Some(e),
            }
        };
        self.paint_cloud_restore(cx);
        if let Some(said) = said {
            self.set_status(cx, said);
        }
    }
}
