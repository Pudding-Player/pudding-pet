const menu = document.querySelector(".pet-menu");
const buttons = [...menu.querySelectorAll("button")];
let closing = false;
let revision = 0;

window.__closePetMenu = (action = "dismiss") => {
  if (closing) return;
  closing = true;
  const closingRevision = revision;
  menu.classList.add("closing");
  setTimeout(() => {
    if (closingRevision === revision) {
      window.ipc.postMessage(JSON.stringify({ type: "menu-action", action }));
    }
  }, 150);
};

for (const button of buttons) {
  button.addEventListener("click", () => window.__closePetMenu(button.dataset.action));
}
document.addEventListener("keydown", (event) => {
  const index = buttons.indexOf(document.activeElement);
  if (event.key === "Escape") window.__closePetMenu();
  if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    event.preventDefault();
    const offset = event.key === "ArrowDown" ? 1 : -1;
    const next =
      index < 0
        ? offset > 0
          ? 0
          : buttons.length - 1
        : (index + offset + buttons.length) % buttons.length;
    buttons[next].focus();
  }
  if (event.key === "Home") buttons[0].focus();
  if (event.key === "End") buttons.at(-1).focus();
});
window.__openPetMenu = () => {
  revision += 1;
  closing = false;
  menu.classList.remove("closing", "ready");
  // Show the native window before requesting frames; hidden WebViews suspend them.
  window.ipc.postMessage(JSON.stringify({ type: "menu-ready" }));
  requestAnimationFrame(() =>
    requestAnimationFrame(() => {
      menu.classList.add("ready");
    }),
  );
};
window.__openPetMenu();
