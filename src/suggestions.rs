//! Search suggestions: a dropdown under the bar's search field, filled as the user types.

use super::*;
use objc2_app_kit::{NSAnimatablePropertyContainer, NSCellImagePosition, NSTextAlignment};

const MAX_ROWS: usize = 8;
const ROW_HEIGHT: f64 = 34.;
static HTTP: std::sync::LazyLock<ureq::Agent> =
    std::sync::LazyLock::new(|| crate::power_services::http_agent(Duration::from_secs(3)));

fn download(query_url: &str) -> Option<String> {
    let mut response = HTTP.get(query_url).call().ok()?;
    if !response.status().is_success() {
        return None;
    }
    response
        .body_mut()
        .with_config()
        .limit(64 * 1024)
        .read_to_string()
        .ok()
}

/// A superseded or dismissed reply must never change the current rows. A failed
/// current reply is an empty result, not a reason to leave old rows actionable.
fn finish_reply(
    pending: &Cell<Option<u64>>,
    request: u64,
    query: &str,
    body: Option<&str>,
) -> Option<Vec<String>> {
    if pending.get() != Some(request) {
        return None;
    }
    pending.set(None);
    let mut items = body
        .and_then(|body| core::parse_suggestions(body.as_bytes()))
        .filter(|(echo, _)| echo == query)
        .map_or_else(Vec::new, |(_, items)| items);
    items.truncate(MAX_ROWS);
    Some(items)
}

pub(crate) struct Suggestions {
    pub root: Retained<NSBox>,
    stack: Retained<NSStackView>,
    rows: RefCell<Vec<Retained<NSBox>>>,
    items: RefCell<Vec<String>>,
    recent: RefCell<Vec<String>>,
    selected: Cell<Option<usize>>,
    open: Cell<bool>,
    request: Cell<u64>,
    pending: Cell<Option<u64>>,
    /// The literal query, restored when leaving an arrow-key preview.
    typed: RefCell<String>,
}

impl Suggestions {
    /// Lays the (hidden) dropdown over `content`, just under `search` and as wide as it.
    pub fn new(mtm: MainThreadMarker, content: &NSView, search: &NSView) -> Self {
        let root = ui::floating(mtm, 14.);
        root.setHidden(true);
        let stack = NSStackView::new(mtm);
        stack.setOrientation(NSUserInterfaceLayoutOrientation::Vertical);
        stack.setSpacing(0.);
        stack.setEdgeInsets(objc2_foundation::NSEdgeInsets {
            top: 6.,
            left: 6.,
            bottom: 6.,
            right: 6.,
        });
        stack.setTranslatesAutoresizingMaskIntoConstraints(false);
        root.addSubview(&stack);
        content.addSubview(&root);
        ui::pin_edges(&stack, &root);
        ui::activate(&[
            root.topAnchor()
                .constraintEqualToAnchor_constant(&search.bottomAnchor(), 6.),
            root.leadingAnchor()
                .constraintEqualToAnchor(&search.leadingAnchor()),
            root.trailingAnchor()
                .constraintEqualToAnchor(&search.trailingAnchor()),
        ]);
        Self {
            root,
            stack,
            rows: RefCell::new(Vec::new()),
            items: RefCell::new(Vec::new()),
            recent: RefCell::new(Vec::new()),
            selected: Cell::new(None),
            open: Cell::new(false),
            request: Cell::new(0),
            pending: Cell::new(None),
            typed: RefCell::new(String::new()),
        }
    }

    pub fn remember(&self, query: String) {
        let mut history = self.recent.borrow_mut();
        history.retain(|old| !old.eq_ignore_ascii_case(&query));
        history.truncate(MAX_ROWS - 1);
        history.insert(0, query);
    }

    pub fn is_visible(&self) -> bool {
        self.open.get()
    }

    pub fn hide(&self) {
        self.pending.set(None);
        self.invalidate_rows();
        if !self.open.replace(false) {
            self.root.setHidden(true);
            return;
        }
        let root = self.root.clone();
        let fading = root.clone();
        motion::animate(
            0.12,
            false,
            move || fading.animator().setAlphaValue(0.),
            move || {
                if root.alphaValue() == 0. {
                    root.setHidden(true);
                }
            },
        );
    }

    fn invalidate_rows(&self) {
        self.select(None);
        let mut items = self.items.borrow_mut();
        for row in self.rows.borrow().iter().take(items.len()) {
            if let Some(button) = row
                .contentView()
                .and_then(|view| view.downcast::<NSButton>().ok())
            {
                button.setEnabled(false);
            }
        }
        items.clear();
    }

    fn select(&self, row: Option<usize>) {
        let previous = self.selected.replace(row);
        if previous == row {
            return;
        }
        let rows = self.rows.borrow();
        for index in [previous, row].into_iter().flatten() {
            let view = &rows[index];
            motion::fill_transition(view, 0.12);
            let fill = if row == Some(index) {
                cinema_bar::accent_alpha(0.22)
            } else {
                NSColor::clearColor()
            };
            view.setFillColor(&fill);
        }
    }
}

impl AppDelegate {
    pub(crate) fn show_recent_searches(&self) {
        if let (Some(bar), Some(list)) = (self.ivars().bar.get(), self.ivars().suggestions.get())
            && bar.search.stringValue().length() == 0
        {
            list.typed.borrow_mut().clear();
            self.show_search_rows(list, list.recent.borrow().clone(), true);
        }
    }
    pub(crate) fn search_text_changed(&self, text: String) {
        let Some(list) = self.ivars().suggestions.get() else {
            return;
        };
        let empty = text.trim().is_empty();
        let request = core::autocomplete_query(&text).map(|_| {
            let next = list.request.get().wrapping_add(1);
            list.request.set(next);
            next
        });
        list.pending.set(request);
        *list.typed.borrow_mut() = text;
        unsafe {
            let _: () = msg_send![<NSObject as ClassType>::class(),
                cancelPreviousPerformRequestsWithTarget: self,
                selector: sel!(requestSuggestions:), object: Option::<&AnyObject>::None];
        }
        if empty {
            self.show_search_rows(list, list.recent.borrow().clone(), true);
        } else if request.is_some() {
            // Keep the panel in place while the new query is pending, but neither
            // the old buttons nor their keyboard selection can submit anything.
            list.invalidate_rows();
            unsafe {
                let _: () = msg_send![self, performSelector: sel!(requestSuggestions:),
                    withObject: Option::<&AnyObject>::None, afterDelay: 0.1f64];
            }
        } else {
            list.hide();
        }
    }

    pub(crate) fn fetch_suggestions(&self) {
        if let (Some(bar), Some(list)) = (self.ivars().bar.get(), self.ivars().suggestions.get())
            && bar.search.currentEditor().is_some()
            && let Some(request) = list.pending.get()
        {
            let url = core::suggestions_url(list.typed.borrow().trim());
            std::thread::spawn(move || {
                let body = download(url.as_str());
                on_main(move |this| this.on_suggestions(request, body.as_deref()));
            });
        }
    }

    fn on_suggestions(&self, request: u64, body: Option<&str>) {
        let ivars = self.ivars();
        let (Some(list), Some(bar)) = (ivars.suggestions.get(), ivars.bar.get()) else {
            return;
        };
        if bar.search.currentEditor().is_none() {
            return;
        }
        let Some(items) = finish_reply(&list.pending, request, list.typed.borrow().trim(), body)
        else {
            return;
        };
        if items.is_empty() {
            list.hide();
        } else {
            self.show_search_rows(list, items, false);
        }
    }

    fn show_search_rows(&self, list: &Suggestions, items: Vec<String>, recent: bool) {
        let mtm = self.mtm();
        let mut rows = list.rows.borrow_mut();
        for index in rows.len()..items.len() {
            let button = NSButton::new(mtm);
            button.setBordered(false);
            typography::regular(&button, 14.);
            button.setAlignment(NSTextAlignment::Left);
            button.setImagePosition(NSCellImagePosition::ImageLeading);
            button.setContentTintColor(Some(&NSColor::labelColor()));
            // Clicking must not take focus from the search field.
            button.setRefusesFirstResponder(true);
            button.setTag(index as NSInteger);
            unsafe {
                button.setTarget(Some(self));
                button.setAction(Some(sel!(suggestionClicked:)));
            }
            let row = NSBox::new(mtm);
            row.setBoxType(NSBoxType::Custom);
            row.setTitlePosition(NSTitlePosition::NoTitle);
            row.setBorderWidth(0.);
            row.setFillColor(&NSColor::clearColor());
            row.setCornerRadius(8.);
            row.setContentViewMargins(NSSize::new(8., 0.));
            row.setContentView(Some(&button));
            row.setTranslatesAutoresizingMaskIntoConstraints(false);
            list.stack.addArrangedSubview(&row);
            ui::activate(&[
                row.heightAnchor().constraintEqualToConstant(ROW_HEIGHT),
                row.widthAnchor()
                    .constraintEqualToAnchor_constant(&list.stack.widthAnchor(), -12.),
            ]);
            rows.push(row);
        }
        let (symbol, label) = if recent {
            ("clock.arrow.circlepath", "Recent search")
        } else {
            ("magnifyingglass", "Search")
        };
        let icon = ui::symbol(symbol, label);
        for (index, row) in rows.iter().enumerate() {
            let item = items.get(index);
            if let Some(item) = item
                && let Some(button) = row
                    .contentView()
                    .and_then(|view| view.downcast::<NSButton>().ok())
            {
                button.setTitle(&ns(item));
                button.setImage(icon.as_deref());
                button.setEnabled(true);
            }
            row.setHidden(item.is_none());
        }
        drop(rows);
        let show = !items.is_empty();
        let was_open = list.open.replace(show);
        if show {
            self.lower_notice();
            list.root.setAlphaValue(1.);
            list.root.setHidden(false);
            if !was_open {
                motion::scale_in(&list.root, 0.98, 0., 6.);
            }
        } else {
            list.root.setHidden(true);
        }
        *list.items.borrow_mut() = items;
        list.select(None);
    }

    /// Arrow keys move through the list, putting the suggestion in the field as YouTube does;
    /// Escape restores any previewed query and closes the list. Returns whether the key was handled.
    pub(crate) fn search_command(&self, command: Sel) -> bool {
        let ivars = self.ivars();
        let (Some(list), Some(bar)) = (ivars.suggestions.get(), ivars.bar.get()) else {
            return false;
        };
        if command == sel!(cancelOperation:) && (list.is_visible() || list.pending.get().is_some())
        {
            if list.selected.get().is_some() {
                put_in_search(&bar.search, &list.typed.borrow());
            }
            list.hide();
            return true;
        }
        let count = list.items.borrow().len();
        if count == 0 {
            return false;
        }
        let next = match (command, list.selected.get()) {
            (c, None) if c == sel!(moveDown:) => Some(0),
            (c, Some(row)) if c == sel!(moveDown:) => Some((row + 1).min(count - 1)),
            (c, Some(0)) if c == sel!(moveUp:) => None,
            (c, Some(row)) if c == sel!(moveUp:) => Some(row - 1),
            (c, None) if c == sel!(moveUp:) => return true,
            (c, _) if c == sel!(insertNewline:) => {
                list.hide();
                return false;
            }
            _ => return false,
        };
        list.select(next);
        let text = next.map_or_else(
            || list.typed.borrow().clone(),
            |row| list.items.borrow()[row].clone(),
        );
        put_in_search(&bar.search, &text);
        true
    }

    pub(crate) fn hide_suggestions(&self) {
        if let Some(list) = self.ivars().suggestions.get() {
            list.hide();
        }
    }

    pub(crate) fn open_suggestion(&self, row: usize) {
        let ivars = self.ivars();
        let (Some(list), Some(bar)) = (ivars.suggestions.get(), ivars.bar.get()) else {
            return;
        };
        let Some(text) = list.items.borrow().get(row).cloned() else {
            return;
        };
        bar.search.setStringValue(&ns(&text));
        self.action_search(sel!(searchSubmitted:), &bar.search);
    }
}

fn put_in_search(search: &objc2_app_kit::NSSearchField, text: &str) {
    let value = ns(text);
    search.setStringValue(&value);
    if let Some(editor) = search.currentEditor() {
        editor.setSelectedRange(objc2_foundation::NSRange::new(value.length(), 0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn successful_rows_clear_when_the_next_query_fails() {
        for reply in [None, Some("<html>"), Some(r#"["old",["stale"]]"#)] {
            let pending = Cell::new(Some(1));
            let rows = finish_reply(&pending, 1, "old", Some(r#"["old",["old result"]]"#));
            assert_eq!(rows.unwrap(), ["old result"]);
            pending.set(Some(2));
            let rows = finish_reply(&pending, 2, "new", reply);
            assert_eq!(rows, Some(Vec::new()));
            assert_eq!(pending.get(), None);
        }
    }

    #[test]
    fn download_reports_http_errors_and_read_timeouts() {
        use std::io::{Read, Write};
        use std::net::{TcpListener, TcpStream};

        let request = |reply: &[u8]| {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            let url = format!("http://{addr}/");
            std::thread::scope(|scope| {
                let server = scope.spawn(|| {
                    let (mut stream, _) = listener.accept().unwrap();
                    stream
                        .set_read_timeout(Some(Duration::from_secs(4)))
                        .unwrap();
                    let mut headers = Vec::new();
                    while !headers.ends_with(b"\r\n\r\n") {
                        let mut buf = [0; 1];
                        stream.read_exact(&mut buf).unwrap();
                        headers.push(buf[0]);
                    }
                    stream.write_all(reply).unwrap();
                    if reply.is_empty() {
                        assert_eq!(
                            stream.read(&mut [0]).unwrap(),
                            0,
                            "timeout should close the open response"
                        );
                    }
                });
                let result = download(&url);
                // Unblock accept if the HTTP client failed before reaching loopback.
                drop(TcpStream::connect(addr));
                server.join().unwrap();
                result
            })
        };
        assert_eq!(
            request(b"HTTP/1.1 503 Unavailable\r\nContent-Length: 0\r\n\r\n"),
            None
        );
        assert_eq!(request(b""), None);
    }

    #[test]
    fn dismissed_and_retyped_queries_ignore_successful_late_replies() {
        let reply = Some(r#"["cats",["cats and dogs"]]"#);
        let pending = Cell::new(None);
        assert_eq!(finish_reply(&pending, 1, "cats", reply), None);
        pending.set(Some(2));
        assert_eq!(finish_reply(&pending, 1, "cats", reply), None);
        assert_eq!(
            finish_reply(&pending, 2, "cats", reply).unwrap(),
            ["cats and dogs"]
        );
    }

    #[test]
    fn failed_reply_does_not_clear_newer_results_or_pending_query() {
        let pending = Cell::new(Some(2));
        assert_eq!(finish_reply(&pending, 1, "new", None), None);
        assert_eq!(pending.get(), Some(2));
        let rows = finish_reply(&pending, 2, "new", Some(r#"["new",["new result"]]"#));
        assert_eq!(rows.unwrap(), ["new result"]);
        assert_eq!(finish_reply(&pending, 1, "new", None), None);
        assert_eq!(finish_reply(&pending, 2, "new", None), None);
    }
}
