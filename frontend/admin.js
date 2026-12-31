import { $, api, el, rupiah } from "/common.js";

const form = $("#product");
const field = (name) => form.elements.namedItem(name);

function say(text, isError = false) {
  const s = $("#status");
  s.textContent = text;
  s.classList.toggle("error", isError);
  if (text) s.scrollIntoView({ block: "nearest" });
}

function showLogin() {
  $("#login").hidden = false;
  $("#dashboard").hidden = true;
  $("#logout").hidden = true;
}

/** Menjalankan aksi, menampilkan hasil, dan mencegah klik ganda. */
async function run(button, action, success) {
  if (button) button.disabled = true;
  try {
    say("");
    await action();
    if (success) say(success);
  } catch (e) {
    if (e.status === 401) showLogin();
    say(e.message, true);
  } finally {
    if (button) button.disabled = false;
  }
}

const onSubmit = (selector, action, success) =>
  $(selector).addEventListener("submit", (ev) => {
    ev.preventDefault();
    run(ev.submitter, () => action(ev.target), success);
  });

function setPhoto(url) {
  field("image_url").value = url;
  $("#preview").hidden = $("#remove-photo").hidden = !url;
  if (url) $("#preview").src = url;
}

function resetProduct() {
  form.reset();
  field("id").value = "";
  setPhoto("");
  $("#product-title").textContent = "Tambah produk";
}

function edit(p) {
  resetProduct();
  for (const k of ["id", "name", "price", "stock", "description", "toco_url"]) field(k).value = p[k];
  field("category_id").value = p.category_id || "";
  field("published").checked = p.published;
  setPhoto(p.image_url);
  $("#product-title").textContent = "Edit produk";
  form.scrollIntoView();
}

const action = (label, className, fn) =>
  el("button", { type: "button", className, onclick: (ev) => run(ev.target, fn) }, label);

async function loadProducts() {
  const products = await api("/admin/products");
  $("#product-list").replaceChildren(
    ...products.map((p) =>
      el("div", { className: "list-item" },
        el("div", {},
          el("strong", {}, p.name),
          el("div", { className: "muted" }, `${rupiah(p.price)} · stok ${p.stock} · ${p.published ? "Terbit" : "Draf"}`)),
        el("div", { className: "row" },
          action("Edit", "btn ghost", () => edit(p)),
          action(p.published ? "Sembunyikan" : "Terbitkan", "btn ghost", async () => {
            await api(`/admin/products/${p.id}`, { method: "PUT", body: { ...p, published: !p.published } });
            resetProduct();
            await loadProducts();
          }),
          action("Hapus", "btn danger", async () => {
            if (!confirm(`Hapus "${p.name}"?`)) return;
            await api(`/admin/products/${p.id}`, { method: "DELETE" });
            resetProduct();
            await loadProducts();
          })))),
  );
}

async function loadCategories() {
  const categories = await api("/categories");
  const selected = field("category_id").value;
  field("category_id").replaceChildren(
    el("option", { value: "" }, "Tanpa kategori"),
    ...categories.map((c) => el("option", { value: c.id }, c.name)),
  );
  field("category_id").value = categories.some((c) => c.id === selected) ? selected : "";
  $("#category-list").replaceChildren(
    ...categories.map((c) =>
      el("div", { className: "list-item" },
        el("span", {}, c.name),
        el("div", { className: "row" },
          action("Ubah nama", "btn ghost", async () => {
            const name = prompt("Nama kategori", c.name);
            if (!name) return;
            await api(`/admin/categories/${c.id}`, { method: "PUT", body: { name } });
            await Promise.all([loadCategories(), loadProducts()]);
          }),
          action("Hapus", "btn danger", async () => {
            if (!confirm(`Hapus kategori "${c.name}"? Produknya tidak ikut terhapus.`)) return;
            await api(`/admin/categories/${c.id}`, { method: "DELETE" });
            await Promise.all([loadCategories(), loadProducts()]);
          })))),
  );
}

async function loadSettings() {
  const s = await api("/settings");
  for (const input of $("#settings").elements) if (input.name) input.value = s[input.name] ?? "";
}

async function showDashboard() {
  await api("/admin/me");
  $("#login").hidden = true;
  $("#dashboard").hidden = false;
  $("#logout").hidden = false;
  await loadCategories();
  await Promise.all([loadProducts(), loadSettings()]);
}

onSubmit("#login", async (f) => {
  await api("/admin/login", { method: "POST", body: Object.fromEntries(new FormData(f)) });
  f.reset();
  await showDashboard();
});

onSubmit("#product", async () => {
  const id = field("id").value;
  const body = {
    name: field("name").value,
    category_id: field("category_id").value || null,
    price: Number(field("price").value),
    stock: Number(field("stock").value),
    description: field("description").value,
    toco_url: field("toco_url").value,
    image_url: field("image_url").value,
    published: field("published").checked,
  };
  await api(id ? `/admin/products/${id}` : "/admin/products", { method: id ? "PUT" : "POST", body });
  resetProduct();
  await loadProducts();
}, "Produk tersimpan.");

onSubmit("#category", async (f) => {
  await api("/admin/categories", { method: "POST", body: Object.fromEntries(new FormData(f)) });
  f.reset();
  await loadCategories();
}, "Kategori ditambahkan.");

onSubmit("#settings", async (f) => {
  await api("/admin/settings", { method: "PUT", body: Object.fromEntries(new FormData(f)) });
  await loadSettings();
}, "Pengaturan tersimpan.");

onSubmit("#password", async (f) => {
  await api("/admin/password", { method: "PUT", body: Object.fromEntries(new FormData(f)) });
  f.reset();
}, "Password diganti.");

$("#file").addEventListener("change", (ev) => {
  const file = ev.target.files[0];
  if (!file) return;
  const save = form.querySelector("button.btn:not(.ghost)");
  run(save, async () => {
    const data = new FormData();
    data.append("file", file);
    say("Mengunggah foto…");
    setPhoto((await api("/admin/upload", { method: "POST", body: data })).url);
    say("Foto terunggah. Klik Simpan untuk menerapkan.");
  });
});
$("#remove-photo").addEventListener("click", () => {
  setPhoto("");
  $("#file").value = "";
});
$("#cancel").addEventListener("click", resetProduct);
$("#logout").addEventListener("click", (ev) =>
  run(ev.target, async () => {
    await api("/admin/logout", { method: "POST" });
    resetProduct();
    showLogin();
  }));

showDashboard().catch((e) => {
  showLogin();
  if (e.status !== 401) say(e.message, true);
});
