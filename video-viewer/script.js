/* COLD COLOSSEUM Asset Viewer — vanilla JS, no dependencies.
 *
 * Data flow:
 *   data/categories.json -> category navigation
 *   data/assets.json     -> asset registry (id/name/category/type/path/...)
 *
 * Asset paths in assets.json are repository-root-relative (e.g.
 * "captures/skill.mp4"). The viewer lives in /video-viewer/, so ASSET_BASE
 * points one level up. Thumbnails are viewer-local ("thumbnails/x.jpg").
 */
"use strict";

/* Asset `path` values in assets.json are repository-root-relative.
 * The viewer normally sits in /video-viewer/ next to captures/ and
 * assets/, so "../" resolves correctly on GitHub Pages AND on standard
 * hosting (../ from site root just stays at root). As a fallback for
 * setups where the media folders were copied inside the viewer
 * directory, "./" is tried if the first URL fails to load. */
const ASSET_BASES = ["../", "./"];
const MEDIA_BASE = ""; // same directory as the viewer

let categories = [];
let assets = [];
let activeCategory = "all";
let activeTag = null;
let query = "";

const $ = (sel) => document.querySelector(sel);

function resolve(path, base) {
  return new URL(base + path, window.location.href).href;
}

function assetUrl(asset, baseIndex = 0) {
  return resolve(asset.path, ASSET_BASES[baseIndex]);
}

function thumbUrl(asset) {
  if (asset.thumbnail) return resolve(asset.thumbnail, MEDIA_BASE);
  // Images double as their own thumbnails; videos without one get a placeholder.
  if (asset.type === "image") return assetUrl(asset);
  return null;
}

/* ---------------- Data loading ---------------- */

async function loadData() {
  const [catRes, assetRes] = await Promise.all([
    fetch("data/categories.json"),
    fetch("data/assets.json"),
  ]);
  if (!catRes.ok || !assetRes.ok) throw new Error("アセットレジストリの読み込みに失敗しました");
  categories = (await catRes.json()).categories || [];
  assets = (await assetRes.json()).assets || [];
}

/* ---------------- Rendering ---------------- */

function renderNav() {
  const nav = $("#category-nav");
  nav.querySelectorAll(".nav-item[data-category]").forEach((b) => b.remove());
  for (const cat of categories) {
    const count = assets.filter((a) => a.category === cat.id).length;
    const btn = document.createElement("button");
    btn.className = "nav-item" + (activeCategory === cat.id ? " active" : "");
    btn.dataset.category = cat.id;
    btn.innerHTML = `${escapeHtml(cat.name)} <span class="count">${count}</span>`;
    btn.addEventListener("click", () => {
      activeCategory = cat.id;
      nav.querySelectorAll(".nav-item").forEach((b) => b.classList.toggle("active", b === btn));
      renderGrid();
    });
    nav.appendChild(btn);
  }
  const allBtn = nav.querySelector('.nav-item[data-category="all"]');
  if (allBtn) {
    allBtn.classList.toggle("active", activeCategory === "all");
    allBtn.onclick = () => {
      activeCategory = "all";
      nav.querySelectorAll(".nav-item").forEach((b) => b.classList.toggle("active", b === allBtn));
      renderGrid();
    };
  }
}

function filteredAssets() {
  const q = query.trim().toLowerCase();
  return assets.filter((a) => {
    if (activeCategory !== "all" && a.category !== activeCategory) return false;
    if (activeTag && !(a.tags || []).includes(activeTag)) return false;
    if (!q) return true;
    const hay = `${a.name} ${a.description || ""} ${(a.tags || []).join(" ")}`.toLowerCase();
    return hay.includes(q);
  });
}

function collectTags(list) {
  const set = new Set();
  for (const a of list) for (const t of a.tags || []) set.add(t);
  return [...set].sort();
}

function renderGrid() {
  const list = filteredAssets();
  $("#result-count").textContent = `${list.length} 件のアセット`;
  $("#empty").hidden = list.length > 0;

  const grid = $("#grid");
  grid.innerHTML = "";
  for (const asset of list) {
    const card = document.createElement("article");
    card.className = "card";
    card.tabIndex = 0;
    card.setAttribute("role", "button");
    card.setAttribute("aria-label", asset.name);

    const thumb = document.createElement("div");
    thumb.className = "card-thumb";
    const img = document.createElement("img");
    const src = thumbUrl(asset);
    if (src) {
      img.src = src;
      img.alt = asset.name;
      img.loading = "lazy";
      img.decoding = "async";
    } else {
      img.alt = "";
      img.style.background = "#000";
    }
    thumb.appendChild(img);
    if (asset.type === "video") {
      const badge = document.createElement("div");
      badge.className = "play-badge";
      badge.innerHTML = "<span>&#9654;</span>";
      thumb.appendChild(badge);
    }

    const body = document.createElement("div");
    body.className = "card-body";
    body.innerHTML = `
      <h3 class="card-title">${escapeHtml(asset.name)}</h3>
      <p class="card-desc">${escapeHtml(asset.description || "")}</p>
      ${asset.captured_at ? `<p class="card-date">撮影 ${escapeHtml(asset.captured_at)}</p>` : ""}`;

    card.appendChild(thumb);
    card.appendChild(body);
    const open = () => openPreview(asset);
    card.addEventListener("click", open);
    card.addEventListener("keydown", (e) => {
      if (e.key === "Enter" || e.key === " ") { e.preventDefault(); open(); }
    });
    grid.appendChild(card);
  }
  renderTagFilter(list);
}

function renderTagFilter(list) {
  const wrap = $("#tag-filter");
  wrap.innerHTML = "";
  const tags = collectTags(list);
  if (tags.length === 0) return;
  for (const tag of tags) {
    const chip = document.createElement("button");
    chip.className = "tag-chip" + (activeTag === tag ? " active" : "");
    chip.textContent = `#${tag}`;
    chip.addEventListener("click", () => {
      activeTag = activeTag === tag ? null : tag;
      renderGrid();
    });
    wrap.appendChild(chip);
  }
}

/* ---------------- Preview ---------------- */

function openPreview(asset) {
  const overlay = $("#preview-overlay");
  const media = $("#preview-media");
  media.innerHTML = "";

  $("#preview-title").textContent = asset.name;
  $("#preview-desc").textContent = asset.description || "";
  $("#preview-category").textContent =
    categories.find((c) => c.id === asset.category)?.name || asset.category;
  $("#preview-type").textContent = typeLabel(asset.type);
  const capBadge = $("#preview-captured");
  if (asset.captured_at) {
    capBadge.textContent = `撮影 ${asset.captured_at}`;
    capBadge.hidden = false;
  } else {
    capBadge.hidden = true;
  }
  $("#preview-path").textContent = asset.path;

  const tagsWrap = $("#preview-tags");
  tagsWrap.innerHTML = "";
  for (const tag of asset.tags || []) {
    const chip = document.createElement("span");
    chip.className = "tag-chip";
    chip.textContent = `#${tag}`;
    tagsWrap.appendChild(chip);
  }

  const url = assetUrl(asset);
  let baseTried = 0;
  const onMediaError = (el) => {
    // Retry once with the alternate base (./ vs ../) before giving up.
    if (baseTried < ASSET_BASES.length - 1) {
      baseTried += 1;
      el.src = assetUrl(asset, baseTried);
      el.onerror = () => onMediaError(el);
    } else {
      showMediaError(media, asset, el.src);
    }
  };
  if (asset.type === "video") {
    const video = document.createElement("video");
    // H.264/MP4. playsinline keeps playback inline on iOS Safari.
    video.src = url;
    video.controls = true;
    video.playsInline = true;
    video.setAttribute("playsinline", "");
    video.setAttribute("webkit-playsinline", "");
    video.preload = "metadata";
    video.onerror = () => onMediaError(video);
    media.appendChild(video);
  } else if (asset.type === "image") {
    const img = document.createElement("img");
    img.src = url;
    img.alt = asset.name;
    img.onerror = () => onMediaError(img);
    media.appendChild(img);
  } else {
    showMediaError(media, asset, url);
  }

  overlay.hidden = false;
  document.body.style.overflow = "hidden";
  $("#preview-close").focus();
}

function showMediaError(container, asset, url) {
  container.innerHTML = "";
  const el = document.createElement("div");
  el.className = "media-error";
  el.textContent = `「${asset.name}」を読み込めませんでした。\n${url}`;
  container.appendChild(el);
}

function closePreview() {
  const overlay = $("#preview-overlay");
  overlay.hidden = true;
  $("#preview-media").innerHTML = ""; // stops video download/playback
  document.body.style.overflow = "";
}

/* ---------------- Utilities ---------------- */

function typeLabel(type) {
  if (type === "video") return "動画";
  if (type === "image") return "画像";
  return "ファイル";
}



function escapeHtml(s) {
  return String(s).replace(/[&<>"']/g, (c) => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
  }[c]));
}

/* ---------------- Boot ---------------- */

async function init() {
  try {
    await loadData();
  } catch (err) {
    $("#grid").innerHTML = "";
    $("#empty").hidden = false;
    $("#empty").textContent = `アセットレジストリの読み込みに失敗しました: ${err.message}`;
    return;
  }

  // Update "すべてのアセット" count.
  const allBtn = document.querySelector('.nav-item[data-category="all"]');
  if (allBtn) allBtn.innerHTML = `すべてのアセット <span class="count">${assets.length}</span>`;

  renderNav();
  renderGrid();

  $("#search").addEventListener("input", (e) => {
    query = e.target.value;
    renderGrid();
  });
  $("#preview-close").addEventListener("click", closePreview);
  $("#preview-overlay").addEventListener("click", (e) => {
    if (e.target === e.currentTarget) closePreview();
  });
  document.addEventListener("keydown", (e) => {
    if (e.key === "Escape" && !$("#preview-overlay").hidden) closePreview();
  });
}

document.addEventListener("DOMContentLoaded", init);
