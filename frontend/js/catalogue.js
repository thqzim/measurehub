import { api, escapeHtml, debounce } from "./api.js";

const state = {
    search: "",
    manufacturer_id: "",
    equipment_type_id: "",
    page: 1,
    per_page: 10,
};

export async function renderCatalogue(container, navigate, initialSearch = "") {
    if (initialSearch) {
        state.search = initialSearch;
        state.page = 1;
    }

    container.innerHTML = `
        <div class="page-header">
            <div>
                <h1 class="page-title">Equipment Catalogue</h1>
                <p class="page-subtitle">Browse, search, and filter verified agricultural implements and industrial components.</p>
            </div>
            <button class="btn btn-primary" id="cat-new-btn">+ New Submission</button>
        </div>

        <div class="filters-bar">
            <div class="field-group" style="flex:2;">
                <label for="filter-search">Search name, model, or manufacturer</label>
                <input type="search" id="filter-search" class="input" placeholder="e.g. plough, AT-RT-1800, AgroTech" value="${escapeHtml(state.search)}" />
            </div>
            <div class="field-group">
                <label for="filter-manufacturer">Manufacturer</label>
                <select id="filter-manufacturer" class="select">
                    <option value="">All Manufacturers</option>
                </select>
            </div>
            <div class="field-group">
                <label for="filter-type">Category</label>
                <select id="filter-type" class="select">
                    <option value="">All Categories</option>
                </select>
            </div>
            <button class="btn btn-secondary" id="filter-reset-btn">Reset Filters</button>
        </div>

        <div class="card">
            <div id="catalogue-results">
                <div class="state-box">
                    <div class="spinner"></div>
                    <div>Loading equipment catalogue...</div>
                </div>
            </div>
        </div>
    `;

    container.querySelector("#cat-new-btn").addEventListener("click", () => navigate("new-submission"));

    const searchInput = container.querySelector("#filter-search");
    const manufacturerSelect = container.querySelector("#filter-manufacturer");
    const typeSelect = container.querySelector("#filter-type");
    const resetBtn = container.querySelector("#filter-reset-btn");
    const resultsContainer = container.querySelector("#catalogue-results");

    try {
        const [manufacturers, types] = await Promise.all([
            api.getManufacturers(),
            api.getEquipmentTypes(),
        ]);

        manufacturers.forEach((m) => {
            const option = document.createElement("option");
            option.value = String(m.id);
            option.textContent = m.name;
            if (String(m.id) === String(state.manufacturer_id)) option.selected = true;
            manufacturerSelect.appendChild(option);
        });

        types.forEach((t) => {
            const option = document.createElement("option");
            option.value = String(t.id);
            option.textContent = t.name;
            if (String(t.id) === String(state.equipment_type_id)) option.selected = true;
            typeSelect.appendChild(option);
        });
    } catch (error) {
        resultsContainer.innerHTML = `
            <div class="state-box" style="color:var(--red-600);">
                Failed to load filter options: ${escapeHtml(error.message)}
            </div>
        `;
        return;
    }

    async function loadResults() {
        resultsContainer.innerHTML = `
            <div class="state-box">
                <div class="spinner"></div>
                <div>Querying catalogue...</div>
            </div>
        `;

        try {
            const data = await api.getEquipmentList(state);
            const totalPages = Math.max(1, Math.ceil(data.total / data.per_page));

            if (data.items.length === 0) {
                resultsContainer.innerHTML = `
                    <div class="state-box">
                        <strong style="color:var(--navy-950);display:block;margin-bottom:6px;">No matching equipment found</strong>
                        <span>Try adjusting your search keywords or clearing your active filters.</span>
                    </div>
                `;
                return;
            }

            const rows = data.items.map((item) => `
                <tr class="clickable" data-id="${escapeHtml(item.id)}">
                    <td>
                        <div style="font-weight:600;color:var(--navy-950);">${escapeHtml(item.name)}</div>
                        ${item.description ? `<div style="font-size:12px;color:var(--slate-500);max-width:340px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;">${escapeHtml(item.description)}</div>` : ""}
                    </td>
                    <td class="mono">${escapeHtml(item.model_number)}</td>
                    <td>${escapeHtml(item.manufacturer_name)}</td>
                    <td><span class="badge badge-info">${escapeHtml(item.equipment_type_name)}</span></td>
                    <td><span class="badge badge-active">${escapeHtml(item.status)}</span></td>
                    <td class="mono">v${escapeHtml(item.current_version)}</td>
                    <td style="text-align:right;">
                        <button class="btn btn-secondary btn-sm view-detail-btn" data-id="${escapeHtml(item.id)}">View Specs</button>
                    </td>
                </tr>
            `).join("");

            resultsContainer.innerHTML = `
                <div class="table-wrap">
                    <table class="data-table">
                        <thead>
                            <tr>
                                <th>Equipment</th>
                                <th>Model</th>
                                <th>Manufacturer</th>
                                <th>Category</th>
                                <th>Status</th>
                                <th>Version</th>
                                <th></th>
                            </tr>
                        </thead>
                        <tbody>${rows}</tbody>
                    </table>
                </div>
                <div class="pagination">
                    <div>Showing <strong>${data.items.length}</strong> of <strong>${data.total}</strong> records (Page ${data.page} of ${totalPages})</div>
                    <div class="pagination-controls">
                        <button class="btn btn-secondary btn-sm" id="page-prev-btn" ${data.page <= 1 ? "disabled" : ""}>Previous</button>
                        <button class="btn btn-secondary btn-sm" id="page-next-btn" ${data.page >= totalPages ? "disabled" : ""}>Next</button>
                    </div>
                </div>
            `;

            resultsContainer.querySelectorAll("tr.clickable").forEach((row) => {
                row.addEventListener("click", () => navigate("equipment", { id: row.dataset.id }));
            });

            resultsContainer.querySelectorAll(".view-detail-btn").forEach((btn) => {
                btn.addEventListener("click", (e) => {
                    e.stopPropagation();
                    navigate("equipment", { id: btn.dataset.id });
                });
            });

            const prevBtn = resultsContainer.querySelector("#page-prev-btn");
            const nextBtn = resultsContainer.querySelector("#page-next-btn");
            if (prevBtn) {
                prevBtn.addEventListener("click", () => {
                    if (state.page > 1) {
                        state.page -= 1;
                        loadResults();
                    }
                });
            }
            if (nextBtn) {
                nextBtn.addEventListener("click", () => {
                    if (state.page < totalPages) {
                        state.page += 1;
                        loadResults();
                    }
                });
            }
        } catch (error) {
            resultsContainer.innerHTML = `
                <div class="state-box" style="color:var(--red-600);">
                    Failed to fetch equipment records: ${escapeHtml(error.message)}
                </div>
            `;
        }
    }

    const handleSearch = debounce(() => {
        state.search = searchInput.value;
        state.page = 1;
        loadResults();
    }, 280);

    searchInput.addEventListener("input", handleSearch);

    manufacturerSelect.addEventListener("change", () => {
        state.manufacturer_id = manufacturerSelect.value;
        state.page = 1;
        loadResults();
    });

    typeSelect.addEventListener("change", () => {
        state.equipment_type_id = typeSelect.value;
        state.page = 1;
        loadResults();
    });

    resetBtn.addEventListener("click", () => {
        state.search = "";
        state.manufacturer_id = "";
        state.equipment_type_id = "";
        state.page = 1;
        searchInput.value = "";
        manufacturerSelect.value = "";
        typeSelect.value = "";
        loadResults();
    });

    loadResults();
}