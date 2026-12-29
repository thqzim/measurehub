import { api, escapeHtml } from "./api.js";

export async function renderDashboard(container, navigate) {
    container.innerHTML = `
        <div class="state-box">
            <div class="spinner"></div>
            <div>Loading MeasureHub overview...</div>
        </div>
    `;

    try {
        const [equipmentRes, types, manufacturers, attributes] = await Promise.all([
            api.getEquipmentList({ page: 1, per_page: 5 }),
            api.getEquipmentTypes(),
            api.getManufacturers(),
            api.getMeasurementAttributes(),
        ]);

        const rowsHtml = equipmentRes.items.length
            ? equipmentRes.items.map((item) => `
                <tr class="clickable" data-id="${escapeHtml(item.id)}">
                    <td><strong>${escapeHtml(item.name)}</strong></td>
                    <td class="mono">${escapeHtml(item.model_number)}</td>
                    <td>${escapeHtml(item.manufacturer_name)}</td>
                    <td><span class="badge badge-info">${escapeHtml(item.equipment_type_name)}</span></td>
                    <td><span class="badge badge-active">${escapeHtml(item.status)}</span></td>
                    <td class="mono">v${escapeHtml(item.current_version)}</td>
                </tr>
            `).join("")
            : `<tr><td colspan="6" class="state-box">No active equipment records found.</td></tr>`;

        const typesHtml = types.length
            ? types.map((t) => `
                <div style="display:flex;justify-content:space-between;align-items:center;padding:8px 0;border-bottom:1px solid var(--slate-100);">
                    <div>
                        <div style="font-weight:600;color:var(--navy-950);">${escapeHtml(t.name)}</div>
                        <div style="font-size:12px;color:var(--slate-500);">${escapeHtml(t.description || t.code)}</div>
                    </div>
                    <span class="badge badge-muted mono">${escapeHtml(t.code)}</span>
                </div>
            `).join("")
            : `<p style="color:var(--slate-500);margin:0;">No categories available.</p>`;

        container.innerHTML = `
            <div class="page-header">
                <div>
                    <h1 class="page-title">Overview</h1>
                    <p class="page-subtitle">Live snapshot of the MeasureHub equipment and measurement catalogue.</p>
                </div>
                <div style="display:flex;gap:10px;">
                    <button class="btn btn-secondary" id="dash-new-sub-btn">New Submission</button>
                    <button class="btn btn-primary" id="dash-open-cat-btn">Open Equipment Catalogue</button>
                </div>
            </div>

            <div class="stats-grid">
                <div class="stat-card">
                    <div class="stat-label">Active Equipment</div>
                    <div class="stat-value">${escapeHtml(equipmentRes.total)}</div>
                    <div class="stat-meta">From PostgreSQL via GET /api/equipment</div>
                </div>
                <div class="stat-card">
                    <div class="stat-label">Equipment Categories</div>
                    <div class="stat-value">${escapeHtml(types.length)}</div>
                    <div class="stat-meta">Active classifications</div>
                </div>
                <div class="stat-card">
                    <div class="stat-label">Manufacturers</div>
                    <div class="stat-value">${escapeHtml(manufacturers.length)}</div>
                    <div class="stat-meta">Registered OEMs</div>
                </div>
                <div class="stat-card">
                    <div class="stat-label">Measurement Attributes</div>
                    <div class="stat-value">${escapeHtml(attributes.length)}</div>
                    <div class="stat-meta">Standardized parameters &amp; SI units</div>
                </div>
            </div>

            <div class="card" style="margin-bottom:20px;">
                <div class="card-header">
                    <h2 class="card-title">Catalogue Records</h2>
                    <button class="btn btn-ghost btn-sm" id="dash-view-all-btn">View all &rarr;</button>
                </div>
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
                            </tr>
                        </thead>
                        <tbody id="dash-recent-body">
                            ${rowsHtml}
                        </tbody>
                    </table>
                </div>
            </div>

            <div class="grid-2">
                <div class="card">
                    <div class="card-header">
                        <h2 class="card-title">Equipment Categories</h2>
                    </div>
                    <div class="card-body">
                        ${typesHtml}
                    </div>
                </div>
                <div class="card">
                    <div class="card-header">
                        <h2 class="card-title">Registered Manufacturers</h2>
                    </div>
                    <div class="card-body">
                        ${manufacturers.map((m) => `
                            <div style="display:flex;justify-content:space-between;align-items:center;padding:8px 0;border-bottom:1px solid var(--slate-100);">
                                <span style="font-weight:600;">${escapeHtml(m.name)}</span>
                                ${m.website_url
                                    ? `<a href="${escapeHtml(m.website_url)}" target="_blank" rel="noopener noreferrer" style="font-size:12px;color:var(--blue-600);text-decoration:none;">Website &nearr;</a>`
                                    : `<span style="font-size:12px;color:var(--slate-400);">No website</span>`
                                }
                            </div>
                        `).join("")}
                    </div>
                </div>
            </div>
        `;

        container.querySelector("#dash-open-cat-btn").addEventListener("click", () => navigate("catalogue"));
        container.querySelector("#dash-view-all-btn").addEventListener("click", () => navigate("catalogue"));
        container.querySelector("#dash-new-sub-btn").addEventListener("click", () => navigate("new-submission"));

        container.querySelectorAll("#dash-recent-body tr.clickable").forEach((row) => {
            row.addEventListener("click", () => navigate("equipment", { id: row.dataset.id }));
        });
    } catch (error) {
        container.innerHTML = `
            <div class="banner banner-error">
                <div>
                    <strong>Unable to load dashboard data.</strong>
                    <div>Make sure the Rust backend and PostgreSQL are running at http://127.0.0.1:3000. (${escapeHtml(error.message)})</div>
                </div>
            </div>
        `;
    }
}