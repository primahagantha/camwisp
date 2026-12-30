"use strict";

document.body.classList.add("has-js");

const menuToggle = document.getElementById("mobile-menu-toggle");
const mobileMenu = document.getElementById("mobile-nav-drawer");

if (menuToggle && mobileMenu) {
  menuToggle.hidden = false;
  const narrow = window.matchMedia("(max-width: 900px)");

  function showMenu(open) {
    mobileMenu.hidden = !open;
    menuToggle.setAttribute("aria-expanded", String(open));
  }

  menuToggle.addEventListener("click", () => showMenu(mobileMenu.hidden));
  narrow.addEventListener("change", () => showMenu(false));
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && !mobileMenu.hidden) {
      showMenu(false);
      menuToggle.focus();
    }
  });
  document.addEventListener("focusin", (event) => {
    if (event.target !== menuToggle && !mobileMenu.contains(event.target)) showMenu(false);
  });
  document.addEventListener("click", (event) => {
    if (!menuToggle.contains(event.target) && !mobileMenu.contains(event.target)) showMenu(false);
  });
  mobileMenu.addEventListener("click", (event) => {
    const link = event.target.closest("a");
    if (!link) return;
    showMenu(false);
    if (link.hash && link.pathname === location.pathname) {
      const heading = document.getElementById(link.hash.slice(1))
        ?.querySelector("h1, h2, h3");
      if (heading) {
        heading.tabIndex = -1;
        heading.focus({ preventScroll: true });
      }
    }
  });
}

const contents = document.getElementById("guide-contents");
if (contents) {
  const narrow = window.matchMedia("(max-width: 900px)");
  const update = () => { contents.open = !narrow.matches; };
  update();
  narrow.addEventListener("change", update);
}

const heroDownload = document.getElementById("hero-download-btn");
if (heroDownload) {
  const userAgent = navigator.userAgent;
  const platform = navigator.userAgentData?.platform || navigator.platform;
  let download;
  let label;

  if (/Android/i.test(userAgent)) {
    download = document.getElementById("dl-android-apk");
    label = "Download for Android";
  } else if (/Linux/i.test(platform)) {
    download = document.getElementById("dl-linux-tar");
    label = "Download for Linux";
  } else if (!/Win/i.test(platform)) {
    label = "Browse downloads";
  }
  if (label) {
    heroDownload.href = download?.href || "#download";
    document.getElementById("hero-download-label").textContent = label;
  }
}

const signalPreview = document.getElementById("signal-preview");
if (signalPreview) {
  const steps = Array.from(document.querySelectorAll("[data-story]"));
  const laterSteps = steps.slice(1);
  const pathItems = Array.from(signalPreview.querySelectorAll(".signal-path li"));
  const shots = Array.from(signalPreview.querySelectorAll("[data-shot]"));
  const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)");
  const labels = ["Android input", "Camera controls", "CamWisp Camera"];
  const signalLabel = document.getElementById("signal-stage-label");
  let queued = false;

  function syncStory() {
    queued = false;
    if (!signalPreview.getClientRects().length) return;
    const readingLine = window.innerHeight * 0.5;
    const transition = Math.min(150, window.innerHeight * 0.18);
    let position = 0;
    for (const step of laterSteps) {
      const offset = readingLine - step.getBoundingClientRect().top;
      position += Math.max(0, Math.min(1, 0.5 + offset / transition));
    }
    const active = Math.round(position);
    const visual = reducedMotion.matches ? active : position;
    for (const [index, shot] of shots.entries()) {
      const distance = Math.max(-1, Math.min(1, index - visual));
      shot.style.setProperty("--shot-opacity", 1 - Math.abs(distance));
      shot.style.setProperty("--shot-offset", `${distance * 14}px`);
    }
    if (signalPreview.dataset.step === String(active)) return;

    signalPreview.dataset.step = String(active);
    signalLabel.textContent = labels[active];
    for (const [index, item] of pathItems.entries()) {
      if (index === active) item.setAttribute("aria-current", "step");
      else item.removeAttribute("aria-current");
    }
  }

  function queueStory() {
    if (queued) return;
    queued = true;
    window.requestAnimationFrame(syncStory);
  }

  window.addEventListener("scroll", queueStory, { passive: true });
  window.addEventListener("resize", queueStory);
  window.addEventListener("pageshow", queueStory);
  reducedMotion.addEventListener("change", queueStory);
  steps.forEach((step) => step.addEventListener("focusin", queueStory));
  queueStory();
}

const studio = document.getElementById("studio-controls");
if (studio) {
  const screen = document.getElementById("studio-screen");
  const background = document.getElementById("studio-background");
  const fileInput = document.getElementById("studio-file");
  const fileLabel = document.getElementById("studio-file-label");
  const blur = document.getElementById("studio-blur");
  const blurLabel = document.getElementById("studio-blur-label");
  const grade = document.getElementById("studio-grade");
  const strength = document.getElementById("studio-strength");
  const strengthLabel = document.getElementById("studio-strength-label");
  const framing = document.getElementById("studio-framing");
  const lock = document.getElementById("studio-lock");
  const zoom = document.getElementById("studio-zoom");
  const reset = document.getElementById("studio-reset");
  const custom = document.getElementById("custom-backdrop");
  const status = document.getElementById("studio-status");
  const overlays = Array.from(studio.querySelectorAll("[data-overlay]"));
  let customUrl = "";
  let uploadAttempt = 0;
  let overlay = "off";
  let locked = false;
  let zoomed = false;

  function updateGrade() {
    const amount = Number(strength.value) / 100;
    const grades = {
      natural: "none",
      warm: `sepia(${.25 * amount}) saturate(${1 + .18 * amount})`,
      cool: `saturate(${1 - .22 * amount}) hue-rotate(${12 * amount}deg)`,
      vibrant: `saturate(${1 + .5 * amount}) contrast(${1 + .08 * amount})`,
      mono: `grayscale(${amount})`,
    };
    screen.style.setProperty("--grade", grades[grade.value]);
    strengthLabel.hidden = grade.value === "natural";
  }

  function updatePreview(message) {
    const pointing = overlay === "pointer";
    screen.dataset.background = background.value;
    screen.dataset.overlay = overlay;
    screen.dataset.zoom = String(zoomed);
    screen.style.setProperty("--blur", blur.value + "px");
    screen.style.setProperty("--frame-x", framing.value + "%");
    updateGrade();
    fileLabel.hidden = background.value !== "image";
    blurLabel.hidden = background.value !== "blur";
    lock.disabled = zoom.disabled = reset.disabled = pointing;
    framing.disabled = locked;
    lock.setAttribute("aria-pressed", String(locked));
    zoom.setAttribute("aria-pressed", String(zoomed));
    for (const button of overlays) {
      button.setAttribute("aria-pressed", String(button.dataset.overlay === overlay));
    }

    const backgroundName = background.value === "image" && !customUrl
      ? "Sample backdrop"
      : background.selectedOptions[0].textContent;
    const details = [backgroundName, zoomed ? "2×" : "1×"];
    if (locked) details.push("Framing locked");
    if (pointing) details.push("Gesture commands paused");
    if (overlay === "halo") details.push("Halo on");
    if (grade.value !== "natural") details.push(grade.selectedOptions[0].textContent);
    status.value = message || details.join(" · ");
  }

  async function loadBackground() {
    const attempt = ++uploadAttempt;
    const file = fileInput.files[0];
    if (!file) return;
    const allowed = ["image/png", "image/jpeg", "image/webp", "image/avif"];

    try {
      if (!allowed.includes(file.type)) throw new Error("Unsupported image type");
      const candidate = URL.createObjectURL(file);
      const image = new Image();
      try {
        image.src = candidate;
        await image.decode();
        if (attempt !== uploadAttempt) return;
        if (customUrl) URL.revokeObjectURL(customUrl);
        customUrl = candidate;
        custom.style.backgroundImage = "url(" + candidate + ")";
      } finally {
        if (customUrl !== candidate) URL.revokeObjectURL(candidate);
      }
      updatePreview();
    } catch {
      if (attempt !== uploadAttempt) return;
      fileInput.value = "";
      updatePreview("Could not load the image. Choose a PNG, JPEG, WebP or AVIF.");
    }
  }

  studio.addEventListener("submit", (event) => event.preventDefault());
  background.addEventListener("change", () => updatePreview());
  blur.addEventListener("input", () => screen.style.setProperty("--blur", blur.value + "px"));
  strength.addEventListener("input", updateGrade);
  framing.addEventListener("input", () => screen.style.setProperty("--frame-x", framing.value + "%"));
  grade.addEventListener("change", () => updatePreview());
  fileInput.addEventListener("change", loadBackground);

  for (const button of overlays) {
    button.addEventListener("click", () => {
      overlay = overlay === button.dataset.overlay ? "off" : button.dataset.overlay;
      if (overlay === "pointer") zoomed = false;
      updatePreview();
    });
  }
  lock.addEventListener("click", () => {
    locked = !locked;
    updatePreview();
  });
  zoom.addEventListener("click", () => {
    zoomed = !zoomed;
    updatePreview();
  });
  reset.addEventListener("click", () => {
    locked = zoomed = false;
    framing.value = 0;
    updatePreview();
  });

  document.getElementById("studio-inputs").disabled = false;
  studio.querySelector(".studio-static-note").hidden = true;
  updatePreview();
}
