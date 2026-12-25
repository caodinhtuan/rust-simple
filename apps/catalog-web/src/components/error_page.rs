//! Shared full-page presentation for recoverable application errors.

use crate::i18n::I18n;
use leptos::prelude::*;

#[component]
pub(crate) fn error_page(
    status: u16,
    title_key: &'static str,
    description_key: &'static str,
    action_key: &'static str,
    #[prop(optional)] hint_key: Option<&'static str>,
    #[prop(optional)] retry: bool,
    #[prop(optional)] on_retry: Option<Callback<()>>,
    #[prop(optional)] retrying: Option<ReadSignal<bool>>,
) -> impl IntoView {
    let i18n = expect_context::<I18n>();

    view! {
      <main
        class=concat!(
          "flex overflow-y-auto fixed inset-0 justify-center items-center p-4 sm:p-8 z-[200] min-h-dvh bg-[#111a2d] ",
          "text-[#17243b]",
        )
        role="main"
      >
        <div class="absolute inset-0 pointer-events-none overflow-clip" aria-hidden="true">
          <span class="absolute -left-28 -top-36 rounded-full size-80 bg-[#f3a33b]"></span>
          <span class="absolute -right-20 -bottom-44 rounded-full size-[30rem] bg-[#1767b9]"></span>
          <span class="absolute rounded-full top-[12%] right-[13%] size-32 border-[18px] border-[#f0a23a]/80"></span>
          <span class="absolute rounded-full bottom-[12%] left-[12%] size-20 border-[12px] border-[#6bb8e8]/60"></span>
        </div>

        <section
          class=concat!(
            "grid overflow-hidden relative w-full max-w-6xl min-h-[min(42rem,calc(100dvh-4rem))] rounded-[2rem] ",
            "bg-[#fffdf9] shadow-[0_28px_90px_-28px_rgba(0,0,0,.62)] error-page-enter ",
            "md:grid-cols-[minmax(0,1fr)_minmax(18rem,.92fr)]",
          )
          role="alert"
          aria-live="assertive"
        >
          <div class="flex flex-col justify-center p-7 sm:p-10 lg:p-16">
            <div class="flex gap-3 items-center mb-8">
              <span class="grid place-items-center rounded-2xl size-11 bg-[#fff0dc] text-[#e98223]">
                <lucide_leptos::CircleAlert size=21 />
              </span>
              <div>
                <p class="mb-0 text-sm font-extrabold tracking-tight text-[#17243b]">
                  {move || i18n.text("ui-app-name")}
                </p>
                <p class="mb-0 text-xs font-medium text-[#748096]">{move || i18n.text("ui-error-label")}</p>
              </div>
            </div>

            <p class="mb-1 font-black leading-[.88] text-[#ee8c2d] text-[clamp(5rem,15vw,10rem)] tracking-[-.075em]">
              {status}
            </p>
            <p class="mb-3 text-xs font-extrabold uppercase text-[#e27d20] tracking-[.2em]">
              {move || i18n.text("ui-error-label")}
            </p>
            <h1 class="mb-3 max-w-xl text-2xl font-extrabold leading-tight sm:text-3xl text-[#1c2941]">
              {move || i18n.text(title_key)}
            </h1>
            <p class="mb-8 max-w-lg text-sm leading-7 sm:text-base text-[#657187]">
              {move || i18n.text(description_key)}
            </p>

            <div class="flex flex-wrap gap-3 items-center">
              <Show
                when=move || retry
                fallback=move || {
                  view! {
                    <a
                      class=concat!(
                        "inline-flex gap-2 justify-center items-center py-3 px-6 text-sm font-bold text-white ",
                        "rounded-xl ",
                        "transition duration-200 hover:shadow-lg hover:-translate-y-0.5 min-h-12 bg-[#ed8a2d] ",
                        "shadow-[0_8px_18px_-8px_rgba(224,119,28,.8)] motion-reduce:transition-none ",
                        "hover:bg-[#d9751e] ",
                        "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#ed8a2d]",
                      )
                      href="/"
                    >
                      <lucide_leptos::House size=16 />
                      {move || i18n.text(action_key)}
                    </a>
                  }
                }
              >
                <button
                  type="button"
                  class=concat!(
                    "inline-flex gap-2 justify-center items-center py-3 px-6 text-sm font-bold text-white rounded-xl ",
                    "transition duration-200 hover:shadow-lg hover:-translate-y-0.5 disabled:opacity-60 min-h-12 ",
                    "bg-[#ed8a2d] ",
                    "shadow-[0_8px_18px_-8px_rgba(224,119,28,.8)] motion-reduce:transition-none hover:bg-[#d9751e] ",
                    "focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-[#ed8a2d]",
                  )
                  disabled=move || retrying.is_some_and(|checking| checking.get())
                  on:click=move |_| {
                    if let Some(on_retry) = on_retry {
                      on_retry.run(());
                    } else if let Some(window) = web_sys::window() {
                      let _ = window.location().reload();
                    }
                  }
                >
                  <Show
                    when=move || retrying.is_some_and(|checking| checking.get())
                    fallback=|| view! { <lucide_leptos::RefreshCw size=16 /> }
                  >
                    <span class="rounded-full border-2 border-white animate-spin size-4 border-t-transparent"></span>
                  </Show>
                  {move || i18n.text(action_key)}
                </button>
              </Show>
              {hint_key
                .map(|key| view! { <span class="text-xs leading-5 text-[#748096]">{move || i18n.text(key)}</span> })}
            </div>
          </div>

          <div
            class=concat!(
              "flex relative justify-center items-center py-8 px-5 md:px-8 md:min-h-full error-page-art min-h-64 ",
              "overflow-clip bg-[#f7e9d6] sm:min-h-80",
            )
            aria-hidden="true"
          >
            <span class="absolute rounded-full top-[11%] right-[12%] size-24 bg-[#f2c36e]/55 sm:size-36"></span>
            <span class="absolute rounded-full bottom-[10%] left-[5%] size-32 bg-[#d7e8ee] sm:size-48"></span>
            <svg
              class="relative w-full max-w-[30rem] drop-shadow-sm"
              viewBox="0 0 520 390"
              fill="none"
              xmlns="http://www.w3.org/2000/svg"
            >
              <path d="M110 310C124 250 180 213 260 213C340 213 396 250 410 310V340H110V310Z" fill="#2F79B7" />
              <path
                d="M177 111L307 82L390 171L260 200L177 111Z"
                fill="#FFFDF9"
                stroke="#DBA85B"
                stroke-width="7"
                stroke-linejoin="round"
              />
              <path
                d="M177 111V209L260 294V200L177 111Z"
                fill="#F7DFAE"
                stroke="#DBA85B"
                stroke-width="7"
                stroke-linejoin="round"
              />
              <path
                d="M260 200V294L390 263V171L260 200Z"
                fill="#F2C66F"
                stroke="#DBA85B"
                stroke-width="7"
                stroke-linejoin="round"
              />
              <path
                d="M211 132L243 157L229 178L260 201L286 191L311 216L344 207"
                stroke="#6FA5A9"
                stroke-width="8"
                stroke-linecap="round"
                stroke-linejoin="round"
              />
              <path d="M296 105L306 131L329 140L306 148L296 174L287 148L264 140L287 131L296 105Z" fill="#ED8A2D" />
              <path d="M137 325C137 277 157 239 189 239C217 239 231 269 234 301L237 340H137V325Z" fill="#EE8B32" />
              <circle cx="184" cy="221" r="25" fill="#D98D5D" />
              <path
                d="M162 218C162 196 176 184 195 188C207 191 213 201 212 211C197 210 183 213 173 224L162 218Z"
                fill="#28344A"
              />
              <path d="M309 340L315 282C318 252 334 231 356 231C382 231 399 261 397 292L394 340H309Z" fill="#4C91C5" />
              <circle cx="355" cy="211" r="24" fill="#B96F48" />
              <path
                d="M333 207C335 184 351 172 371 179C383 183 390 194 388 207C370 200 352 201 338 214L333 207Z"
                fill="#313B52"
              />
              <path d="M194 262L239 248L260 294L216 308L194 262Z" fill="#F4C76D" />
              <path d="M326 254L290 241L260 294L300 307L326 254Z" fill="#F4C76D" />
              <path d="M108 341H412" stroke="#23344D" stroke-width="9" stroke-linecap="round" />
            </svg>
          </div>
        </section>
      </main>
    }
}
