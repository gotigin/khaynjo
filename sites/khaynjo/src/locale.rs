//! khaynjo.com words. English is the source (`EN`, keyed by a stable id);
//! every other catalogue language is `translations/<code>.tsv` in this crate
//! — one `key<TAB>text` line per `EN` key, in this order, `{placeholders}`
//! kept. The runtime (catalogue, `#l=` bridge, packs, the widget walker) is
//! shared with the other Kumkaj sites: `sites/_shared/i18n/site_i18n.rs`.
//!
//! **Page copy** in `ui.rs` is matched by its English text: a Label /
//! Markdown / Button whose text is an `EN` value shows that key's
//! translation. Text the site sets from code goes through `App::tr`.
//! `tests::every_ui_string_is_keyed_or_skipped` fails when `ui.rs` gains
//! copy that is neither here nor in `UI_SKIP` (names, numbers, mock-ups).
//!
//! **New or changed English:** edit `EN`, run
//! `./scripts/scaffold-ui-translations.sh --site khaynjo` (adds the key to
//! every pack as a marked stand-in), then write the translations for real
//! (docs/DEV.md § Languages) — the tests fail while stand-ins remain.

use std::collections::HashMap;
use std::sync::OnceLock;

/// Every site key, in pack order.
pub const EN: &[(&str, &str)] = &[
    ("example", "Example"),
    ("free", "Free"),
    ("photo_coming", "Photo coming"),
    ("get_it_on_google_play", "Get it on Google Play"),
    ("get_it_on_microsoft_store", "Get it on Microsoft Store"),
    ("whatsapp_for_a_demo", "WhatsApp for a demo"),
    ("menus", "Menus"),
    ("how_it_works", "How it works"),
    ("features", "Features"),
    ("offline", "Offline"),
    ("pricing", "Pricing"),
    ("faq", "FAQ"),
    ("login", "Login"),
    ("get_it_free", "Get it free"),
    ("restaurant_pos_free_forever", "Restaurant POS · free forever"),
    ("lunch_rush_no_internet_no", "Lunch rush. No internet. No problem."),
    ("khaynjo_runs_your_floor_kitchen", "Khaynjo runs your floor, kitchen and counter on devices you already own — from table to kitchen to bill, with or without the internet."),
    ("android_on_google_play_today", "Android on Google Play · Windows on Microsoft Store · Linux coming."),
    ("works_with_no_internet", "Works with no internet"),
    ("your_books_stay_on_your", "Your books stay on your devices"),
    ("n_115_languages_on_screen", "115+ languages on screen"),
    ("your_floor_at_a_glance", "Your floor at a glance"),
    ("tap_a_table_to_walk", "Tap a table to walk it through a visit. Same colours and words as the app — and a table frees only once it is paid."),
    ("every_country", "EVERY COUNTRY"),
    ("every_country_at_your_counter", "Every country at your counter"),
    ("one_famous_dish_from_every", "One famous dish from every country — the English name, the name in their own script, and the dish in English. Put those words on your menu. The world keeps moving past; pause or search when you want to look."),
    ("find_a_country_or_dish", "Find a country or dish — e.g. India, biryani, Japan"),
    ("one_famous_dish_per_country", "One famous dish per country — the parade loops the whole world."),
    ("how_a_service_runs", "HOW A SERVICE RUNS"),
    ("one_table_start_to_finish", "One table, start to finish."),
    ("watch_a_table_go_from", "Watch a table go from Seated to Paid — the same steps and colours your staff see in the app."),
    ("occupied", "Occupied"),
    ("in_kitchen", "In kitchen"),
    ("food_ready", "Food ready"),
    ("served", "Served"),
    ("bill_printed", "Bill printed"),
    ("paid", "Paid"),
    ("seat_the_table_take_the", "Seat the table, take the order"),
    ("mark_the_table_occupied_the", "Mark the table Occupied the moment guests sit. Add dishes, pick a size, add extras, and type a note for the kitchen — right at the table."),
    ("sizes_and_add_ons", "Sizes and add-ons"),
    ("pick_one_size_add_optional", "Pick one size; add optional extras up to the limit you set."),
    ("a_note_per_dish", "A note per dish"),
    ("less_spicy_travels_with_the", "“Less spicy” travels with the dish it belongs to."),
    ("t4_occupied", "T4 · Occupied"),
    ("note_less_salt", "Note: less salt"),
    ("one_ticket_per_kitchen_station", "One ticket per kitchen station"),
    ("send_the_order_and_each", "Send the order and each station gets only its own dishes — numbered per day, with the table, the waiter and every note. Never a price: the kitchen cooks, the counter bills."),
    ("prints_itself", "Prints itself"),
    ("send_and_the_ticket_prints", "Send, and the ticket prints at the right station — nobody carries it."),
    ("example_ticket", "Example ticket"),
    ("the_kitchen_sees_what_to", "The kitchen sees what to cook now"),
    ("on_the_kitchen_screen_tickets", "On the kitchen screen tickets move New → Preparing → Ready with one tap. Older tickets warm in colour, “To cook now” counts every dish waiting, and mains can hold until the starters go."),
    ("new", "New"),
    ("preparing", "Preparing"),
    ("ready", "Ready"),
    ("example_kitchen_screen", "Example kitchen screen"),
    ("settle_any_way_the_guest", "Settle any way the guest pays"),
    ("cash_with_change_to_return", "Cash with change to return, UPI with the amount already in the QR, part payment, or Due on the customer's khata. Split by item, by seat or evenly. The table frees only when its bill is paid."),
    ("tips_stay_apart", "Tips stay apart"),
    ("a_tip_is_recorded_on", "A tip is recorded on its own — never mixed into sales."),
    ("t4_bill_printed", "T4 · Bill printed"),
    ("bill", "Bill"),
    ("customer_paid_cash", "Customer paid (cash)"),
    ("return_to_customer", "Return to customer"),
    ("close_the_day_you_can", "Close the day you can trust"),
    ("count_the_drawer_against_the", "Count the drawer against the float, cash taken, tips and cash paid out — short or over is named. Print the shift slip, then open the day report by staff, order type, hour and dish, with cancels, comps and tips."),
    ("shift_close", "Shift close"),
    ("opening_float", "Opening float"),
    ("cash_taken", "+ cash taken"),
    ("cash_tips", "+ cash tips"),
    ("cash_paid_out", "− cash paid out"),
    ("expected_in_the_drawer", "Expected in the drawer"),
    ("counted", "Counted"),
    ("short", "Short"),
    ("everything_else_the_floor_needs", "EVERYTHING ELSE THE FLOOR NEEDS"),
    ("built_for_a_real_service", "Built for a real service."),
    ("the_changes_that_happen_every", "The changes that happen every lunch — handled in the open, with who, when and why kept."),
    ("move_and_merge_tables", "Move and merge tables"),
    ("guests_change_tables_the_order", "Guests change tables — the order and its minutes go with them. Two tables, one bill."),
    ("cancel_after_the_kot", "Cancel after the KOT"),
    ("with_a_reason_cooked_or", "With a reason, cooked or not, and who approved it. The kitchen gets a cancel slip."),
    ("complimentary_dishes", "Complimentary dishes"),
    ("a_comp_stays_on_the", "A comp stays on the bill at ₹ 0, with the reason and the approver."),
    ("rights_per_person", "Rights per person"),
    ("each_action_is_allowed_allowed", "Each action is allowed, allowed with a manager PIN, or not allowed — person by person."),
    ("your_menu_your_words", "Your menu, your words"),
    ("search_by_name_or_short", "Search by name or short code, with aliases in another language — “ptk” finds Paneer tikka."),
    ("area_prices_and_happy_hour", "Area prices and happy hour"),
    ("a_dearer_price_in_the", "A dearer price in the AC room; breakfast menus and happy-hour prices by the clock."),
    ("customer_khata", "Customer khata"),
    ("part_payments_and_due_go", "Part payments and Due go on the customer's account in Parties, settled later."),
    ("reports_that_answer_questions", "Reports that answer questions"),
    ("sales_by_staff_order_type", "Sales by staff, order type, hour and dish — with cancels, comps and tips listed."),
    ("internet_down", "INTERNET DOWN?"),
    ("the_internet_went_down_the", "The internet went down. The counter didn't."),
    ("orders_kitchen_tickets_bills_and", "Orders, kitchen tickets, bills and the day book live on your own devices. When the internet drops in the middle of lunch, nothing in your restaurant waits for it — and there is no account with us to sign in to."),
    ("right_now_mid_lunch", "Right now, mid-lunch"),
    ("router_no_internet", "Router: no internet"),
    ("counter_taking_orders_and_settling", "Counter: taking orders and settling bills"),
    ("day_book_every_bill_saved", "Day book: every bill saved on this device"),
    ("captains_tablets_and_the_kitchen", "Captains' tablets and the kitchen screen: working together on your own Wi-Fi"),
    ("eyebrow_pricing", "PRICING"),
    ("free_forever_on_your_devices", "Free forever on your devices."),
    ("software_capability_is_not_what", "Software capability is not what we sell. Run the whole of Khaynjo on your own devices at no cost — nothing is locked behind a plan."),
    ("khaynjo_on_your_devices", "Khaynjo on your devices"),
    ("forever", "forever"),
    ("every_feature", "Every feature"),
    ("floor_kitchen_billing_day_close", "Floor, kitchen, billing, day close, reports — the full app."),
    ("no_per_seat_charge", "No per-seat charge"),
    ("no_charge_per_table_waiter", "No charge per table, waiter, order or device."),
    ("no_account_with_us", "No account with us"),
    ("day_to_day_service_needs", "Day-to-day service needs no sign-up and no internet."),
    ("khaynjo_cloud_optional", "Khaynjo Cloud · optional"),
    ("yearly_cloud_if_you_want", "Yearly cloud if you want it"),
    ("steady_6_000_swift_12", "Free for offline use, always. Live cloud from ₹5,000/yr ex-tax for 10 GB, then ₹300 per extra GB."),
    ("shop_plans_at_shop_sign", "Configure cloud at /shop · sign in at /account"),
    ("open_cloud_shop", "Open cloud shop"),
    ("questions", "QUESTIONS"),
    ("asked_before_every_first_service", "Asked before every first service."),
    ("do_i_need_the_internet", "Do I need the internet?"),
    ("no_orders_kots_bills_and", "No. Orders, KOTs, bills and the day book work with no internet. You need it once to download the app."),
    ("where_are_my_bills_kept", "Where are my bills kept?"),
    ("on_your_own_device_in", "On your own device, in your shop — not on our servers. To update, use Google Play or Microsoft Store Update — never uninstall and reinstall (that wipes the books). Make backup copies from Settings and keep them wherever you like."),
    ("which_devices_does_it_run", "Which devices does it run on?"),
    ("android_phones_and_tablets_today", "Android from Google Play, Windows from Microsoft Store. Linux packages are on their way."),
    ("does_it_print_kots_and", "Does it print KOTs and bills?"),
    ("yes_on_thermal_printers_you", "Yes — on thermal printers you set up in Settings → Printers, one kitchen ticket per station."),
    ("can_my_staff_use_their", "Can my staff use their own language?"),
    ("yes_the_screens_come_in", "Yes. The screens come in 115+ languages, Arabic and Urdu right-to-left, and dish names can carry aliases in another script."),
    ("what_does_it_cost", "What does it cost?"),
    ("nothing_on_your_own_devices", "Nothing on your own devices — every feature, forever. You pay only for what runs on our servers: live cloud from ₹5,000/yr ex-tax (10 GB); open /shop to buy."),
    ("ready_for_lunch", "READY FOR LUNCH?"),
    ("run_your_next_service_on", "Run your next service on Khaynjo."),
    ("free_on_google_play_want", "Free on Google Play and Microsoft Store. Want a walk-through first? Message us on WhatsApp."),
    ("privacy", "Privacy"),
    ("terms", "Terms"),
    ("cancellation", "Cancellation"),
    ("photo_credits", "Photo credits"),
    ("cloud_shop", "Cloud shop"),
    ("account", "Account"),
    ("cta_installers_note", "Installers go up here once each one passes a clean-machine install. Until then, ask for a demo on WhatsApp."),
    ("cta_whatsapp_soon", "The WhatsApp demo line opens soon. Your message will read: “{message}”."),
    ("shelf_no_match", "No country or dish matches that search."),
    ("shelf_search_note", "Search pauses the parade; clear it to resume or stay paused as you left it."),
    ("floor_meta_min", "{min} min"),
    ("floor_meta_min_bill", "{min} min · ₹ {amount}"),
    ("floor_meta_paid", "₹ {amount} paid"),
    // ---- HTML pages: account, shop (data-i18n; site-i18n.js) and the shop script.
    ("acct_page_title", "Account — Khaynjo"),
    ("acct_lede", "One account for the site and apps — same form whether you’re new or returning."),
    ("acct_email", "Email"),
    ("acct_name_optional", "Name (optional)"),
    ("acct_password", "Password"),
    ("acct_continue", "Continue"),
    ("acct_forgot", "Forgot password?"),
    ("acct_reset_hint", "We’ll email a reset link. Use the same address you signed up with."),
    ("acct_send_reset", "Send reset link"),
    ("acct_cancel", "Cancel"),
    ("acct_or_continue", "or continue with"),
    ("acct_phone", "Phone"),
    ("acct_mobile", "Mobile number"),
    ("acct_send_sms", "Send SMS code"),
    ("acct_sms_code", "SMS code"),
    ("acct_sms_expired", "SMS session expired — request a new code."),
    ("acct_auth_timeout", "Could not reach sign-in services. Check your connection and refresh."),
    ("acct_confirm_code", "Confirm code"),
    ("acct_signed_in", "Signed in"),
    ("acct_signed_in_as", "Signed in as"),
    ("acct_status", "Status"),
    ("acct_sign_in_methods", "Sign-in methods"),
    ("acct_cloud_username", "Cloud username"),
    ("acct_resend_verify", "Resend verification email"),
    ("acct_sign_out", "Sign out"),
    ("acct_current_password", "Current password"),
    ("acct_email_for_password", "Email for password sign-in"),
    ("acct_new_password", "New password"),
    ("acct_confirm_new_password", "Confirm new password"),
    ("acct_add_way", "Add another way to sign in"),
    ("acct_link_hint", "Link methods to the same account so you can recover access if one fails."),
    ("acct_link_google", "Link Google"),
    ("acct_link_microsoft", "Link Microsoft"),
    ("acct_link_github", "Link GitHub"),
    ("acct_link_phone", "Link phone"),
    ("acct_send_sms_link", "Send SMS to link"),
    ("acct_confirm_link_phone", "Confirm & link phone"),
    ("shop_page_title", "Shop — Khaynjo"),
    ("shop_lede", "Live cloud: ₹5,000/yr ex-tax for 10 GB, then ₹300 per extra GB. Tax at checkout."),
    ("shop_free_title", "Free for offline use, always"),
    ("shop_free_body", "Everything Khaynjo does on your own devices is free, with no time limit and no locked features: billing, kitchen, stock, reports and extra tills on your shop's own network. Our code is public on GitHub for anyone to read."),
    ("shop_paid_body", "You pay only for what runs on our servers and costs us money: the live cloud, and services built on it such as WhatsApp bills through Wadhu Connect and SMS through our cloud (coming soon). These services need a live cloud year, starting from the smallest one. We keep the cloud's price low, so it costs much less than similar restaurant software usually charges."),
    ("shop_cart", "Cart"),
    ("shop_cart_empty_hint", "Your cart is empty. Choose live cloud storage (GB)."),
    ("shop_checkout", "Checkout"),
    ("shop_clear", "Clear"),
    ("shop_checkout_next", "Checkout continues on your Account page, where the payment window opens."),
    ("pay_gst_hint", "Buying for a GST-registered business? In the payment window, choose to add a tax number and enter your GSTIN. Paddle, who sells and bills our cloud for us, then puts your business name and GSTIN on the invoice. Forgot it? Write to support@gotigin.com with your GSTIN and we add it to that invoice."),
    ("shop_state_checking", "Checking whether you are signed in…"),
    ("shop_state_sign_in", "To buy, sign in with the Khaynjo account your shop's app uses (in the app: Settings → Khaynjo account)."),
    ("shop_sign_in", "Sign in to buy"),
    ("shop_other_account", "Use another account"),
    ("shop_state_loading", "Loading your shops…"),
    ("shop_state_load_failed", "Your shops could not be loaded. Check your internet connection and try again."),
    ("shop_try_again", "Try again"),
    ("shop_need_shop_steps", "To buy cloud, your shop must first exist in the Khaynjo app. On your shop's device, open the app and press Create new server if you have not set up a shop there yet. Then open Settings → Khaynjo account and sign in with this account. Your shop then shows up here."),
    ("shop_id_label", "Shop id"),
    ("shop_check_again", "Check again"),
    ("shop_state_pick", "Pick the shop to pay for."),
    ("shop_state_sent_not_yours", "The shop sent from the app is not linked to this account. Pick one of your shops below, or use the account the app signs in with."),
    ("shop_pay_for", "Shop to pay for"),
    ("shop_choose_shop", "Choose a shop…"),
    ("acct_billing_hint", "Live cloud on /shop (storage in GB). Offline use stays free forever."),
    ("shop_cloud_plans", "Cloud offers"),
    ("shop_quota_label", "Quota (GB)"),
    ("shop_configure_hint", "₹5,000/yr for 10 GB, then ₹300 for each extra GB (ex-tax). Tax at checkout."),
    ("shop_live_line", "Live cloud · {gb} GB"),
    ("acct_configure_hint", "Configure live cloud on /shop (from ₹5,000/yr ex-tax)."),
    ("acct_live_min", "from {price} · configure on Shop"),
    ("acct_remaining_after_support", "Remaining to pay for live cloud: {amount}."),
    ("acct_open_shop", "Open shop to configure"),
    ("acct_federated", "Federated sign-in"),
    ("acct_err_invalid_email", "Enter a valid email address."),
    ("acct_err_weak_password", "Use a password with at least 6 characters."),
    ("acct_err_wrong_password", "Wrong password."),
    ("acct_err_invalid_credential", "Email or password is wrong."),
    ("acct_err_popup_closed", "Sign-in window was closed."),
    ("acct_err_popup_cancelled", "Sign-in was cancelled."),
    ("acct_err_unauthorized_domain", "This domain is not authorized for Firebase Auth."),
    ("acct_err_method_disabled", "That sign-in method is not enabled yet."),
    ("acct_err_too_many", "Too many attempts. Try again later."),
    ("acct_err_phone_format", "Use a full phone number with country code (e.g. +91…)."),
    ("acct_err_sms_code", "That SMS code is wrong or expired."),
    ("acct_err_no_account", "No account with that email. Continue to create one, or use another method."),
    ("acct_err_recent_login", "For security, sign in again, then retry this change."),
    ("acct_err_credential_in_use", "That sign-in method is already used by another account."),
    ("acct_err_email_in_use", "That email is already used by another account."),
    ("acct_err_already_linked", "That method is already linked to this account."),
    ("acct_err_exists_other_method", "An account already exists with this email using a different sign-in method. Sign in with that method first, then link this one from your account page."),
    ("acct_err_generic", "Something went wrong."),
    ("acct_method_password", "Email & password"),
    ("acct_pw_hint_change", "Change your password. You’ll confirm with the current one."),
    ("acct_pw_hint_add", "Add a password so you can also sign in with email (useful if a provider is unavailable)."),
    ("acct_pw_change", "Change password"),
    ("acct_pw_add", "Add password"),
    ("acct_billing_off", "Billing is not enabled on the cloud API yet."),
    ("price_quote", "Quote"),
    ("price_per_year", "₹{amount}/yr ex-tax"),
    ("acct_pay_received", "Payment received — refreshing your plan…"),
    ("acct_pay_confirm_failed", "Payment went through, but activating the plan failed. Refresh in a moment or try again."),
    ("acct_pay_declined", "Payment was declined or failed"),
    ("acct_pay_failed_detail", "{detail}. Your plan was not changed."),
    ("acct_checkout_closed", "Checkout closed — no payment completed. Your plan is unchanged."),
    ("acct_checkout_failed", "Checkout failed"),
    ("acct_err_cloud_unreachable", "Can't reach the cloud service. Check the internet connection and try again."),
    ("acct_err_signed_out", "Your sign-in has ended. Sign in again, then try again."),
    ("acct_err_shop_other_account", "This shop is linked to another account. Sign in with that account to pay for it."),
    ("acct_err_offer_gone", "This offer has changed. Reload the page and choose again."),
    ("acct_err_out_of_range", "That storage size cannot be bought. Choose again on the Shop page."),
    ("acct_err_payment_service", "The payment could not be started. Try again in a few minutes."),
    ("acct_shops_heading", "Your shops"),
    ("acct_shop_unnamed", "Shop {id}"),
    ("acct_shop_buy", "Buy or renew cloud"),
    ("acct_shop_grace", "{plan} · ended {date} · still syncing for a short time — renew to keep it"),
    ("acct_shop_retrieve_only", "{plan} · ended {date} · not syncing; the backup can still be restored for a short time"),
    ("acct_shop_ended", "{plan} · ended {date}"),
    ("acct_agent_heading", "Agent (optional)"),
    ("acct_agent_hint", "If an agent helped you, enter their agent id. That pays them from Gotigin — nothing extra on your bill."),
    ("acct_agent_id", "Agent id"),
    ("acct_agent_look_up", "Look up"),
    ("acct_agent_role", "How they helped"),
    ("acct_agent_role_sales", "Sales"),
    ("acct_agent_role_support", "Support"),
    ("acct_agent_role_sales_and_support", "Sales & Support"),
    ("acct_agent_continue", "Continue to payment"),
    ("acct_agent_skip", "Continue without an agent"),
    ("acct_agent_not_found", "No active agent with that id."),
    ("acct_agent_no_roles", "This agent has no purchase role available for this shop."),
    ("acct_agent_pick_role", "Choose how the agent helped."),
    ("acct_agent_found", "{name}"),
    ("acct_sales_agent_recorded", "Sales agent: {name} ({id})"),
    ("acct_sales_agent_can_add", "Forgot the sales agent's id when you paid? You can add it here until {date}."),
    ("acct_sales_agent_add", "Add sales agent"),
    ("acct_sales_agent_added", "Sales agent added. Thank you."),
    ("acct_sales_agent_ask_support", "Forgot the sales agent's id when you paid? Write to {mail} with your shop id and the agent's id, and Gotigin will add it."),
    ("acct_sales_agent_onsite_note", "This is only for the agent who sold you the cloud year. Onsite help from an agent has no time limit: ask for it any time on the card “{card}”."),
    ("acct_sales_agent_not_sales", "This agent does not sell cloud years. Check the agent id with them."),
    ("acct_sales_agent_already", "This shop's sales agent is already recorded."),
    ("acct_sales_agent_failed", "The agent could not be added. Try again in a few minutes."),
    ("acct_pay_with", "Pay with {provider}"),
    ("acct_plan_until", "{plan} · until {date}"),
    ("acct_pay_confirm_later", "Your payment went through and is safe. The plan switches on within a few minutes: refresh this page then. You will not be charged again."),
    ("acct_pay_superseded", "We received your payment, but it could not be applied to this shop automatically. We will write to you within 2 working days to apply or refund it. Reference: {ref}"),
    ("acct_pay_unmatched", "Your payment went through, but it could not be matched to this account. Write to {mail} with reference {ref} and we will sort it out."),
    ("acct_pay_sign_in_again", "Your payment went through. Sign in again with the account that paid, and the plan switches on."),
    ("acct_pay_declined_retry", "The payment did not go through, so no money was taken and your plan is unchanged. You can try again in the payment window with another card or method."),
    ("acct_err_pay_window", "The payment window could not open. Check the internet connection, allow khaynjo.com in any ad or content blocker, then try again. Nothing was charged."),
    ("shop_renew_hint", "Buying again for a shop that already has a paid year adds a full year after its current end date. The new storage size applies at once."),
    ("acct_unavailable", "Unavailable"),
    ("acct_continue_hint", "Continue with email, a provider, or phone."),
    ("acct_signed_in_fallback", "(signed in)"),
    ("acct_email_verified", "Email verified"),
    ("acct_email_unverified", "Email not verified yet — check your inbox"),
    ("acct_signed_in_phone", "Signed in with phone"),
    ("acct_none_listed", "None listed yet"),
    ("acct_signed_in_status", "You’re signed in."),
    ("acct_created", "Account created. Check your email to verify when you can."),
    ("acct_reset_sent", "If an account exists for that email, a reset link is on its way. Check your inbox."),
    ("acct_another_method", "another method"),
    ("acct_exists_via", "An account for {email} already exists via {method}. Sign in that way first, then link this provider from your account page."),
    ("acct_enter_current_pw", "Enter your current password."),
    ("acct_relogin_retry", "Sign out and sign in again, then retry."),
    ("acct_pw_mismatch", "New password and confirmation do not match."),
    ("acct_pw_updated", "Password updated."),
    ("acct_enter_email_pw", "Enter an email to use with password sign-in."),
    ("acct_pw_added", "Password added. You can also sign in with email now."),
    ("acct_method_linked", "Sign-in method linked."),
    ("acct_phone_linked", "Phone linked to this account."),
    ("acct_verify_sent", "Verification email sent — check your inbox."),
    ("shop_pricing_soon", "Pricing coming soon"),
    ("shop_request_quote", "Request quote"),
    ("shop_add_to_cart", "Add to cart"),
    ("shop_notify_later", "Notify me later"),
    ("shop_included", "Included"),
    ("shop_in_cart", "{plan} is in your cart."),
    ("shop_remove", "Remove"),
    ("shop_cart_is_empty", "Cart is empty."),
    ("shop_prices_unpublished", "Self-serve prices are not published for this product yet. Request a Custom quote or check back later."),
    ("shop_cart_cleared", "Cart cleared."),
    ("plan_free_title", "Free forever"),
    ("plan_free_blurb", "Full local product on your devices. No cloud fee."),
    ("plan_live_cloud_title", "Live cloud"),
    ("plan_live_cloud_blurb", "Choose the storage (GB) for one shop."),
    ("plan_custom_title", "Custom"),
    ("plan_custom_blurb", "Agreed storage and terms. Quote may be below the self-serve minimum or above."),
    ("lang_search_placeholder", "Search {n} languages…"),
    ("lang_search_label", "Search languages"),
    ("lang_no_match", "No match"),
    // Deleting the account (/account/delete) and coming back (2026-12-24).
    ("del_page_title", "Delete your account — Khaynjo"),
    ("del_heading", "Delete your Khaynjo account"),
    ("del_lede", "Sign in to delete your account, or to get back an account you deleted."),
    ("del_done_heading", "Your account is deleted"),
    ("del_code_save", "Your recovery code. It is shown only once (we also emailed it, if the account had an email). Save it somewhere safe:"),
    ("del_copy", "Copy"),
    ("del_finish", "Finish deleting"),
    ("del_unfinished_text", "You deleted the account of this sign-in, but the sign-in itself was not removed. Press Finish deleting to remove it."),
    ("del_kept_heading", "Your deleted account"),
    ("del_kept_fresh", "To start fresh, do nothing: this new account stays empty, and the kept data is still deleted on its date."),
    ("del_code_heading", "Have a recovery code?"),
    ("del_code_hint", "If you deleted an account and no longer have its email, enter the recovery code you were shown."),
    ("del_code_label", "Recovery code"),
    ("del_code_find", "Find"),
    ("del_card_heading", "Delete this account"),
    ("del_what_intro", "What happens:"),
    ("del_what_signin", "The account is deleted at once. You can no longer sign in with it."),
    ("del_what_sync", "Your shops stop backing up to the cloud, and other devices stop syncing through it."),
    ("del_what_device", "The shop on your own devices stays, with all its sales. You can keep using it without an account."),
    ("del_what_payments", "We keep the records of your payments, as the law requires for tax."),
    ("del_what_paid", "Paid cloud time left stays with its shop until it ends. You can take it back by creating an account with the same email, or with the recovery code."),
    ("del_choice_legend", "Your shops' cloud data (sales, menu, photos, staff, customers)"),
    ("del_purge_now", "Delete it now"),
    ("del_choice_keep", "Keep it, locked, so I can come back for it"),
    ("del_keep_for", "Keep it for"),
    ("del_no_email", "This sign-in has no confirmed email. To come back you will need the recovery code shown after deleting: save it somewhere safe."),
    ("del_err_sign_in_again", "To confirm it is you, sign in again just before deleting."),
    ("del_sign_in_again", "Sign in again"),
    ("del_type_delete", "Type DELETE to confirm"),
    ("del_button", "Delete my account"),
    ("del_link_hint", "Delete your account and its cloud data. The shop on your own devices stays."),
    ("del_link", "Delete account…"),
    ("del_copied", "Copied."),
    ("del_err_keep_too_long", "The data can be kept only until your latest paid year ends, or 30 days without one."),
    ("del_err_not_found", "Nothing is kept for this email or recovery code."),
    ("del_err_generic", "The cloud could not do this now. Try again in a moment."),
    ("del_kept_until", "You deleted an account on {deleted}. Its shops' cloud data is kept until {until}."),
    ("del_kept_paid_only", "You deleted an account on {deleted}. Its cloud data is gone, but paid cloud time is left."),
    ("del_shop_unnamed", "Shop"),
    ("del_shop_paid", "{name}: paid until {date}"),
    ("del_restore", "Restore my shop"),
    ("del_restored", "Restored. Your shop is on this account again. Open the app on the shop's device and sign in with this account to sync it."),
    ("del_restored_paid", "Restored. The paid cloud time is on this account again. Open the app on the shop's device and sign in with this account: the shop fills the cloud again."),
    ("del_purge_confirm", "Press again to delete it for good"),
    ("del_purged", "Deleted. Only payment records and any paid time left are kept."),
    ("del_shops_intro", "Shops on this account:"),
    ("del_keep_until_paid", "Until my paid year ends ({date})"),
    ("del_keep_days", "{n} days"),
    ("del_keep_note", "Kept locked until {date}, then deleted for good. To get it back, create an account with the same email and confirm it, or use the recovery code."),
    ("del_button_keep", "Delete my account, keep the data"),
    ("del_err_type_delete", "Type DELETE (in capital letters) to confirm."),
    ("del_done_kept", "Your shops' cloud data is kept, locked, until {date}. Then it is deleted for good."),
    ("del_done_now", "Your shops' cloud data is deleted."),
    ("del_done_paid", "Paid cloud time runs until {date}. Until then you can take it back for the same shop."),
    ("del_done_device", "The shop on your own devices is not touched."),
    ("del_signin_removed", "Your account and its sign-in are deleted."),
    ("del_signin_left", "Your account is closed, but its sign-in could not be removed. Sign in again on this page and press Finish deleting."),
    ("del_sign_in_now", "Now sign in again to continue deleting."),
    // Onsite help from an agent (account page) and the agent's page (/agent-job).
    ("onsite_err_not_onsite", "This agent does not take onsite jobs. Check the agent id with them."),
    ("onsite_err_too_many", "You already have 5 open requests. Finish or cancel one first."),
    ("onsite_err_state", "This step is no longer possible. The page now shows where the job is."),
    ("onsite_err_fields", "Fill in every field."),
    ("onsite_err_amount", "The payment service cannot take this amount. We have been told and will contact you about the quote."),
    ("onsite_err_pay_off", "Payments for onsite help are not open yet. Try again later."),
    ("onsite_err_generic", "That did not work. Try again in a few minutes."),
    ("onsite_no_shop_yet", "No shop yet, or not in this list"),
    ("onsite_sent", "Request sent. The agent gets an email and sends you a quote here."),
    ("onsite_st_requested", "Waiting for {agent} to send a quote."),
    ("onsite_st_quoted", "{agent} sent a quote. Gotigin is checking it."),
    ("onsite_st_approved", "Your quote is ready. Pay Gotigin to confirm the job."),
    ("onsite_st_paid", "Paid. {agent} will come and do the work."),
    ("onsite_st_done", "{agent} says the work is done. Is your shop running? If you do not answer by {date}, we take it that it is."),
    ("onsite_st_running", "Your shop is running. Support from {agent} until {date}."),
    ("onsite_st_complaint", "We received your complaint. The agent's payments not yet made are stopped, and we will contact you."),
    ("onsite_st_refunded", "Closed with a refund of {amount} before tax (the tax on it comes back too)."),
    ("onsite_st_closed", "Finished."),
    ("onsite_st_cancelled", "Cancelled."),
    ("onsite_st_declined", "{agent} could not take this job. Nothing was paid."),
    ("onsite_job_ref", "Job {ref}"),
    ("onsite_note", "Note: {note}"),
    ("onsite_pay", "Pay {amount} + tax"),
    ("onsite_running", "My shop is running"),
    ("onsite_requote", "Ask for a new quote"),
    ("onsite_cancel", "Cancel request"),
    ("onsite_complain", "I'm not satisfied"),
    ("onsite_pay_rule4", "You pay Gotigin, not the agent. If you are not satisfied, the part not yet paid to the agent is refunded to you. If the agent never comes, we send another agent or refund everything."),
    ("pay_gst_hint_onsite", "Buying for a GST-registered business? In the payment window, choose to add a tax number and enter your GSTIN."),
    ("onsite_q_work", "Work"),
    ("onsite_q_travel", "Travel"),
    ("onsite_q_other", "Other costs"),
    ("onsite_q_total", "Total before tax"),
    ("onsite_q_support", "Includes {days} days of support after your shop is running."),
    ("onsite_complain_what", "What went wrong?"),
    ("onsite_complain_rule2", "The agent's payments not yet made stop at once, and we look into it. If we refund, you get back the part not yet paid to the agent: {amount} before tax now. If the agent never came, we send another agent or refund everything."),
    ("onsite_complain_send", "Send complaint"),
    ("onsite_complain_done", "Complaint sent. We will contact you."),
    ("onsite_paid", "Payment received. The agent has been told to go ahead."),
    ("onsite_paying", "Payment received. Confirming…"),
    ("onsite_pay_failed", "The payment did not go through, so no money was taken. You can try again with another card or method."),
    ("agent_err_link", "This link does not open a job. It may have been replaced by a newer one: use the link in Gotigin's latest email."),
    ("agent_err_quote2", "Check the amounts: none may be below 0, the total must be above 0, and support at most 45 days."),
    ("agent_err_over_max", "The total is above {max}. Agree a lower price with the customer, or ask Gotigin to allow more for this job."),
    ("agent_st_requested", "Talk to the customer, agree the price, and send your quote."),
    ("agent_st_quoted", "Quote sent. Gotigin is checking it; you can still change it until then."),
    ("agent_st_approved", "Gotigin approved your quote. Wait for the customer to pay before you start."),
    ("agent_st_paid", "The customer has paid Gotigin. Go ahead with the work."),
    ("agent_st_done", "Work marked done. Waiting for the customer to confirm the shop is running."),
    ("agent_st_running", "The shop is running. Support continues until the support days end."),
    ("agent_st_complaint", "The customer has complained. Your payments not yet made are on hold while Gotigin looks into it."),
    ("agent_st_refunded", "Closed with a refund to the customer."),
    ("agent_st_closed", "Finished: every part is paid."),
    ("agent_st_cancelled", "The customer cancelled this request."),
    ("agent_st_declined", "You declined this job."),
    ("agent_preview", "Total {total} before tax. Gotigin keeps {share}% ({gotigin}). You receive {agent}, in parts."),
    ("agent_part_1", "when the customer has paid"),
    ("agent_part_2", "when the shop is running"),
    ("agent_part_after", "{days} days after the shop is running, with no open complaint"),
    ("agent_part_paid_days", "{days} days after the customer has paid"),
    ("agent_ps_due", "due now"),
    ("agent_ps_waiting", "not yet due"),
    ("agent_ps_due_on", "due on {date}"),
    ("agent_ps_held", "on hold (complaint)"),
    ("agent_ps_paid", "paid"),
    ("agent_ps_refunded", "refunded to the customer"),
    ("agent_ps_reclaim", "to pay back to Gotigin"),
    ("agent_ps_recovered", "paid back"),
    ("agent_part_line", "{percent}% · {amount} · {when}"),
    ("agent_pay_total", "Total {total} before tax. Gotigin keeps {share}%. You receive {agent}."),
    ("agent_quote_sent", "Quote sent to Gotigin."),
    ("agent_done_sent", "Thank you. The customer has been asked to confirm."),
    ("onsite_heading", "Onsite help from an agent"),
    ("onsite_hint", "An agent can come to your shop to set it up, load your menu and templates, and help you afterwards. You and the agent agree the price. You pay Gotigin, never the agent, and Gotigin pays the agent in parts: if you are not satisfied, the part not yet paid to the agent comes back to you."),
    ("onsite_ask", "Ask an agent for help"),
    ("onsite_your_name", "Your name"),
    ("onsite_phone", "Phone number for the agent"),
    ("onsite_place", "Shop address"),
    ("onsite_shop", "Which shop"),
    ("onsite_needs", "What do you need help with?"),
    ("onsite_share_hint", "Only the agent you name and Gotigin see these details."),
    ("onsite_send", "Send request"),
    ("agent_page_title", "Onsite job — Khaynjo"),
    ("agent_heading", "Your onsite job"),
    ("agent_lede", "This private page is for the agent named in the job. Keep its link to yourself."),
    ("agent_loading", "Opening the job…"),
    ("agent_customer", "Customer"),
    ("agent_quote_heading", "Your quote"),
    ("agent_quote_hint", "Write the price you agreed with the customer, before tax. Paddle adds the tax when the customer pays. Gotigin checks the quote before the customer sees it."),
    ("agent_quote_max", "The total may be at most {max} before tax, travel included."),
    ("agent_work_rupees", "Work (₹)"),
    ("agent_travel_rupees", "Travel (₹)"),
    ("agent_other_rupees", "Other costs (₹)"),
    ("agent_support_days", "Support days included"),
    ("agent_note", "Note for the customer and Gotigin (optional)"),
    ("agent_send_quote", "Send quote"),
    ("agent_decline", "I can't take this job"),
    ("agent_pay_heading", "What you receive"),
    ("agent_done_heading", "After the visit"),
    ("agent_done_hint", "When the work is done, press Work done. The customer is asked to confirm that the shop is running."),
    ("agent_done", "Work done"),
];

/// `ui.rs` text that is not site copy: template defaults the page replaces,
/// names, numbers and the mock tickets / kitchen cards (example print).
#[cfg_attr(not(test), allow(dead_code))]
pub const UI_SKIP: &[&str] = &[
    "Pill",
    "Claim",
    "Point",
    "Detail",
    "Feature",
    "Question?",
    "Answer.",
    "KOT",
    "Items",
    "Column",
    "Line",
    "Country",
    "Local name",
    "Famous dish",
    "T1",
    "Khaynjo",
    "Gotigin",
    "Kumkaj",
    "kumkaj.com",
    "Google Play",
    "Microsoft Store",
    "support@gotigin.com",
    "EN",
    "© 2026 GOTIGIN SOFTWARE & HARDWARE PRIVATE LIMITED",
    "Paneer tikka — Full",
    "+ extra mint chutney",
    "Masala chaas × 2",
    "Butter naan × 4",
    "KOT 27 · HOT KITCHEN",
    "Table T4 · by Captain 1",
    "1  Paneer tikka (Full)",
    "   + extra mint chutney",
    "2  Masala chaas",
    "   note: less salt",
    "4  Butter naan",
    "KOT 31 · T6 · 1 min",
    "2 Veg biryani · 1 Raita",
    "KOT 30 · T2 · 3 min",
    "3 Masala dosa",
    "KOT 27 · T4 · 9 min",
    "1 Paneer tikka · 4 Butter naan",
    "KOT 24 · T1 · 17 min",
    "2 Dal makhani — mains held",
    "KOT 22 · T3 · 21 min",
    "2 Gulab jamun",
];

/// English for `key` ("" for an unknown key — tests forbid that in code).
pub fn en(key: &str) -> &'static str {
    EN.iter()
        .find(|(k, _)| *k == key)
        .map(|(_, v)| *v)
        .unwrap_or("")
}

/// The key whose English is exactly `english` (page copy lookup).
pub fn key_for(english: &str) -> Option<&'static str> {
    static REVERSE: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    REVERSE
        .get_or_init(|| EN.iter().map(|(k, v)| (*v, *k)).collect())
        .get(english)
        .copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::site_i18n::checks;

    const DIR: &str = env!("CARGO_MANIFEST_DIR");

    fn keys() -> Vec<&'static str> {
        EN.iter().map(|(k, _)| *k).collect()
    }

    #[test]
    fn keys_are_unique_and_english_is_unique() {
        let mut seen_k = std::collections::HashSet::new();
        let mut seen_v = std::collections::HashSet::new();
        for (k, v) in EN {
            assert!(seen_k.insert(*k), "duplicate key {k}");
            assert!(seen_v.insert(*v), "duplicate English {v:?} (two keys would fight over one widget)");
            assert!(!v.trim().is_empty(), "{k}: empty English");
        }
    }

    #[test]
    fn every_catalogue_language_translates_every_key() {
        checks::every_language_translates_every_key(DIR, &keys(), &en);
    }

    #[test]
    fn no_text_is_left_in_english_in_most_packs() {
        // 2026-12-15 commercial revise (₹10k min; no self-serve support_only;
        // strip customer-facing agent/support commission wording). Packs hold
        // correct English for these keys until Owner L1 native re-translation
        // (PRODUCTION_READINESS L1). Wrong local prices must not ship.
        const PENDING_L1: &[&str] = &[
            "steady_6_000_swift_12",
            "nothing_on_your_own_devices",
            "shop_lede",
            "shop_cart_empty_hint",
            "acct_billing_hint",
            "shop_configure_hint",
            "acct_configure_hint",
            "acct_live_min",
            "acct_remaining_after_support",
            "plan_live_cloud_blurb",
            "plan_custom_blurb",
            // The agent step's acct_agent_* keys are translated in every pack
            // since 2026-12-17 (native review still wanted, L1) and are
            // guarded here like every other key.
        ];
        checks::no_text_is_left_in_english(DIR, &keys(), &en, PENDING_L1);
    }

    #[test]
    fn every_row_is_stored_as_typed() {
        checks::every_row_is_stored_as_typed(DIR);
    }

    #[test]
    fn every_translation_draws_with_the_site_fonts() {
        checks::every_pack_draws_with_its_fonts(DIR, &crate::script_font_files);
    }

    #[test]
    fn words_are_marked_where_the_script_has_no_spaces() {
        checks::words_are_marked_in_scripts_without_spaces(DIR);
    }

    /// Every quoted `body:` / `text:` / `empty_text:` string in `ui.rs` is an
    /// `EN` value or listed in `UI_SKIP` (or is blank / numbers / an icon).
    /// Account / shop pages (`data-i18n`) and the shop script (`T("key", "English")`).
    #[test]
    fn html_and_script_copy_match_en() {
        checks::html_and_script_copy_match_en(
            DIR,
            &["static/account/index.html", "static/account/delete/index.html", "static/shop/index.html", "static/agent-job/index.html"],
            &["client/shop-app.js", "client/account-app.js", "client/account-delete.js", "client/onsite-jobs.js", "client/agent-job.js"],
            &en,
        );
        // The shared catalogue hands the pages `["key", "English"]` pairs
        // (checkout refusals, plan lines): each must be a key of EN with the
        // same English, or the account page shows English in every language.
        let shared = std::fs::read_to_string(format!("{DIR}/../_shared/shop/catalog.js"))
            .expect("_shared/shop/catalog.js");
        let mut checked = 0;
        for (at, _) in shared.match_indices("[\"") {
            let rest = &shared[at + 2..];
            let Some((key, after)) = rest.split_once('"') else { continue };
            // Message keys only: lists of ids (`["checkout", "gb", …]`) are not words.
            let is_message = ["acct_", "shop_", "plan_", "price_"].iter().any(|p| key.starts_with(p));
            if !is_message || !key.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
                continue;
            }
            let Some(after) = after.strip_prefix(", \"") else { continue };
            let Some((english, _)) = after.split_once("\"]") else { continue };
            let english = english.replace("\\'", "'");

            assert_eq!(en(key), english, "_shared/shop/catalog.js: {key} is missing from EN or its English differs");
            checked += 1;
        }
        assert!(checked >= 10, "found only {checked} [key, English] pairs in catalog.js");
        // shop-app.js builds these keys from the catalogue ids.
        for id in ["free", "live_cloud", "custom"] {
            assert!(!en(&format!("plan_{id}_blurb")).is_empty(), "plan_{id}_blurb missing");
        }
        assert!(!en("plan_free_title").is_empty() && !en("plan_custom_title").is_empty());
        assert!(!en("plan_live_cloud_title").is_empty());
    }

    #[test]
    fn every_ui_string_is_keyed_or_skipped() {
        checks::every_ui_string_is_keyed_or_skipped(include_str!("ui.rs"), &key_for, UI_SKIP);
    }
}
