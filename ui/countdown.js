// Shows the last seconds before the shutdown timer fires. The countdown
// itself runs in the app; this page only displays it and offers a way out.
const { invoke } = window.__TAURI__.core;

const seconds = document.getElementById("seconds");
const cancel = document.getElementById("cancel");

async function refresh() {
  const remaining = await invoke("shutdown_countdown_remaining");
  if (remaining !== null) {
    seconds.textContent = String(remaining);
  }
}

async function cancelShutdown() {
  cancel.disabled = true;
  try {
    await invoke("cancel_shutdown");
  } catch {
    // Let the user try again.
    cancel.disabled = false;
  }
}

cancel.addEventListener("click", cancelShutdown);
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape") cancelShutdown();
});

refresh();
setInterval(refresh, 250);
