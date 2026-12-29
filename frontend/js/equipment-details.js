import { api, escapeHtml, formatBytes } from "./api.js?v=images-2";

function formatVersionDate(value) {
    const date = new Date(value);

    return Number.isNaN(date.getTime())
        ? value
        : date.toLocaleString();
}

// ==========================================
// BUILD EQUIPMENT PDF REPORT
// ==========================================

function buildEquipmentPdfReport(item, images) {
    const generatedAt = new Date().toLocaleString();

    const measurements = Array.isArray(item.measurements)
        ? item.measurements
        : [];

    const photos = Array.isArray(images) ? images : [];

    const measurementRows = measurements.length
        ? measurements.map((m) => `
            <tr>
                <td>
                    <strong>${escapeHtml(m.attribute_name)}</strong>
                    <div class="pdf-muted">${escapeHtml(m.attribute_code)}</div>
                </td>
                <td class="pdf-number">${escapeHtml(m.value)}</td>
                <td>${escapeHtml(m.canonical_unit_symbol)}</td>
                <td class="pdf-number">
                    ${m.tolerance_plus != null
                        ? `+${escapeHtml(m.tolerance_plus)}`
                        : "—"}
                </td>
                <td class="pdf-number">
                    ${m.tolerance_minus != null
                        ? `-${escapeHtml(m.tolerance_minus)}`
                        : "—"}
                </td>
                <td>${escapeHtml(m.notes || "—")}</td>
            </tr>
        `).join("")
        : `
            <tr>
                <td colspan="6">No measurements recorded.</td>
            </tr>
        `;

    const photoCards = photos.length
        ? photos.map((img) => `
            <div class="pdf-photo-card">
                <img
                    src="${escapeHtml(img.url)}"
                    alt="${escapeHtml(img.alt_text || img.original_filename)}"
                />
                <div class="pdf-photo-caption">
                    ${escapeHtml(img.original_filename)}
                    ${img.is_primary ? " (Primary)" : ""}
                </div>
                ${img.alt_text
                    ? `<div class="pdf-muted">${escapeHtml(img.alt_text)}</div>`
                    : ""}
            </div>
        `).join("")
        : `<p>No photographs attached to this equipment record.</p>`;

    return `
        <article id="equipment-pdf-report" class="equipment-pdf-report">

            <header class="pdf-report-header">
                <div class="pdf-brand">
                    <div class="pdf-brand-mark">MH</div>
                    <div>
                        <strong>MeasureHub</strong>
                        <span>Engineering Measurements Database</span>
                    </div>
                </div>

                <div class="pdf-report-title">
                    <h1>Equipment Specification Report</h1>
                    <p>Generated: ${escapeHtml(generatedAt)}</p>
                </div>
            </header>

            <section class="pdf-section">
                <h2>Equipment Identification</h2>

                <div class="pdf-meta-grid">
                    <div class="pdf-meta-item">
                        <span>Equipment Name</span>
                        <strong>${escapeHtml(item.name)}</strong>
                    </div>

                    <div class="pdf-meta-item">
                        <span>Model Number</span>
                        <strong>${escapeHtml(item.model_number)}</strong>
                    </div>

                    <div class="pdf-meta-item">
                        <span>Manufacturer</span>
                        <strong>${escapeHtml(item.manufacturer.name)}</strong>
                    </div>

                    <div class="pdf-meta-item">
                        <span>Equipment Category</span>
                        <strong>${escapeHtml(item.equipment_type.name)}</strong>
                    </div>

                    <div class="pdf-meta-item">
                        <span>Record ID</span>
                        <strong>#${escapeHtml(item.id)}</strong>
                    </div>

                    <div class="pdf-meta-item">
                        <span>Current Version</span>
                        <strong>v${escapeHtml(item.current_version)}</strong>
                    </div>

                    <div class="pdf-meta-item">
                        <span>Record Status</span>
                        <strong>${escapeHtml(item.status)}</strong>
                    </div>
                </div>
            </section>

            <section class="pdf-section">
                <h2>Technical Description</h2>

                <p class="pdf-description">
                    ${escapeHtml(item.description || "No technical description provided.")}
                </p>
            </section>

            <section class="pdf-section">
                <h2>Measurements and Technical Specifications</h2>

                <table class="pdf-measurement-table">
                    <thead>
                        <tr>
                            <th>Parameter</th>
                            <th>Value</th>
                            <th>Unit</th>
                            <th>Tolerance (+)</th>
                            <th>Tolerance (-)</th>
                            <th>Notes</th>
                        </tr>
                    </thead>

                    <tbody>
                        ${measurementRows}
                    </tbody>
                </table>
            </section>

            <section class="pdf-section">
                <h2>Equipment Photographs</h2>

                <div class="pdf-photo-grid">
                    ${photoCards}
                </div>
            </section>

            <footer class="pdf-report-footer">
                Generated by MeasureHub
                &bull;
                Record #${escapeHtml(item.id)}
                &bull;
                Version ${escapeHtml(item.current_version)}
            </footer>

        </article>
    `;
}

// ==========================================
// RENDER EQUIPMENT DETAILS
// ==========================================

export async function renderEquipmentDetails(container, equipmentId, navigate) {
    container.innerHTML = `
        <div class="state-box">
            <div class="spinner"></div>
            <div>Loading equipment specifications...</div>
        </div>
    `;

    try {
        const item = await api.getEquipmentById(equipmentId);

        const images = await api.getEquipmentImages(equipmentId);

        let currentUser = null;

        try {
            currentUser = await api.getCurrentUser();
        } catch {
            // Guests can view images but cannot manage them.
        }

        const canManageImages = ["REVIEWER", "ADMIN"].includes(
            (currentUser?.role || "").toUpperCase()
        );

        const canArchive = canManageImages;

        // ==========================================
        // LOAD VERSION HISTORY
        // ==========================================

        let versions = [];
        let versionsLoadError = null;

        try {
            versions = await api.getEquipmentVersions(equipmentId);
        } catch (error) {
            versionsLoadError = error;
        }

        // ==========================================
        // MEASUREMENT ROWS
        // ==========================================

        const measurementRows = item.measurements.length
            ? item.measurements.map((m) => `
                <tr>
                    <td>
                        <div style="font-weight:600;">
                            ${escapeHtml(m.attribute_name)}
                        </div>
                        <div class="mono" style="font-size:11px;color:var(--slate-500);">
                            ${escapeHtml(m.attribute_code)}
                        </div>
                    </td>
                    <td class="mono" style="font-weight:600;">
                        ${escapeHtml(m.value)}
                    </td>
                    <td>
                        <span class="badge badge-muted mono">
                            ${escapeHtml(m.canonical_unit_symbol)}
                        </span>
                    </td>
                    <td class="mono">
                        ${m.tolerance_plus !== null && m.tolerance_plus !== undefined
                            ? `+${escapeHtml(m.tolerance_plus)}`
                            : "—"}
                    </td>
                    <td class="mono">
                        ${m.tolerance_minus !== null && m.tolerance_minus !== undefined
                            ? `-${escapeHtml(m.tolerance_minus)}`
                            : "—"}
                    </td>
                    <td style="color:var(--slate-600);font-size:12.5px;">
                        ${escapeHtml(m.notes || "—")}
                    </td>
                </tr>
            `).join("")
            : `
                <tr>
                    <td colspan="6" class="state-box">
                        No measurement specifications recorded for this equipment.
                    </td>
                </tr>
            `;

        // ==========================================
        // IMAGE GALLERY
        // ==========================================

        const imagesHtml = images.length
            ? `
                <div style="
                    display:grid;
                    grid-template-columns:repeat(auto-fill,minmax(220px,1fr));
                    gap:16px;
                ">
                    ${images.map((img, index) => `
                        <div style="
                            border:1px solid var(--slate-200);
                            border-radius:var(--radius-md);
                            padding:10px;
                            background:var(--white);
                        ">
                            <a
                                href="${escapeHtml(img.url)}"
                                target="_blank"
                                rel="noopener noreferrer"
                            >
                                <img
                                    src="${escapeHtml(img.url)}"
                                    alt="${escapeHtml(img.alt_text || img.original_filename)}"
                                    loading="lazy"
                                    style="
                                        width:100%;
                                        height:180px;
                                        object-fit:contain;
                                        background:var(--slate-50);
                                        border-radius:var(--radius-sm);
                                    "
                                />
                            </a>

                            <div style="margin-top:10px;">
                                <div style="
                                    display:flex;
                                    justify-content:space-between;
                                    gap:8px;
                                ">
                                    <strong style="
                                        font-size:12.5px;
                                        overflow-wrap:anywhere;
                                    ">
                                        ${escapeHtml(img.original_filename)}
                                    </strong>

                                    ${img.is_primary
                                        ? `<span class="badge badge-active">Primary</span>`
                                        : ""
                                    }
                                </div>

                                <div style="
                                    font-size:11px;
                                    color:var(--slate-500);
                                    margin-top:4px;
                                ">
                                    ${escapeHtml(img.mime_type)}
                                    &middot;
                                    ${formatBytes(img.byte_size)}
                                </div>

                                ${img.alt_text
                                    ? `
                                        <div style="
                                            font-size:12px;
                                            margin-top:5px;
                                            color:var(--slate-600);
                                        ">
                                            ${escapeHtml(img.alt_text)}
                                        </div>
                                    `
                                    : ""
                                }

                                ${canManageImages ? `
                                    <div style="
                                        display:flex;
                                        gap:8px;
                                        margin-top:12px;
                                        flex-wrap:wrap;
                                    ">
                                        ${!img.is_primary ? `
                                            <button
                                                type="button"
                                                class="btn btn-secondary btn-sm"
                                                data-image-action="primary"
                                                data-image-id="${escapeHtml(img.id)}"
                                            >
                                                Make Primary
                                            </button>
                                        ` : ""}

                                        <button
                                            type="button"
                                            class="btn btn-secondary btn-sm"
                                            data-image-action="delete"
                                            data-image-id="${escapeHtml(img.id)}"
                                        >
                                            Delete
                                        </button>
                                    </div>
                                ` : ""}

                                ${canManageImages ? `
                                    <div style="
                                        display:flex;
                                        gap:8px;
                                        margin-top:8px;
                                    ">
                                        <button
                                            type="button"
                                            class="btn btn-ghost btn-sm"
                                            data-image-action="move-up"
                                            data-image-id="${escapeHtml(img.id)}"
                                            ${index === 0 ? "disabled" : ""}
                                        >
                                            ↑ Move Up
                                        </button>

                                        <button
                                            type="button"
                                            class="btn btn-ghost btn-sm"
                                            data-image-action="move-down"
                                            data-image-id="${escapeHtml(img.id)}"
                                            ${index === images.length - 1 ? "disabled" : ""}
                                        >
                                            ↓ Move Down
                                        </button>
                                    </div>
                                ` : ""}
                            </div>
                        </div>
                    `).join("")}
                </div>
            `
            : `
                <div class="image-placeholder-box">
                    <div style="font-weight:600;">
                        No equipment images uploaded
                    </div>
                    <div style="font-size:12px;margin-top:4px;">
                        Images will appear here after upload.
                    </div>
                </div>
            `;

        // ==========================================
        // IMAGE UPLOAD FORM
        // ==========================================

        const imageUploadHtml = canManageImages
            ? `
                <form id="image-upload-form" style="
                    margin-top:20px;
                    padding:16px;
                    border:1px solid var(--slate-200);
                    border-radius:var(--radius-md);
                    background:var(--slate-50);
                ">
                    <h3 style="margin:0 0 12px;font-size:14px;">
                        Upload Equipment Image
                    </h3>

                    <div class="field-group" style="margin-bottom:12px;">
                        <label for="image-file">Choose image</label>

                        <input
                            type="file"
                            id="image-file"
                            name="file"
                            class="input"
                            accept="image/jpeg,image/png,image/webp"
                            required
                        />

                        <div style="font-size:11px;color:var(--slate-500);">
                            JPEG, PNG or WebP. Maximum file size: 10 MB.
                        </div>
                    </div>

                    <div class="field-group" style="margin-bottom:12px;">
                        <label for="image-alt-text">
                            Image description (optional)
                        </label>

                        <input
                            type="text"
                            id="image-alt-text"
                            name="alt_text"
                            class="input"
                            maxlength="500"
                            placeholder="e.g. Front view of the rotary tiller"
                        />
                    </div>

                    <label style="
                        display:flex;
                        align-items:center;
                        gap:8px;
                        margin-bottom:14px;
                    ">
                        <input
                            type="checkbox"
                            name="is_primary"
                            value="true"
                        />
                        Make this the primary image
                    </label>

                    <button
                        type="submit"
                        class="btn btn-primary"
                        id="image-upload-btn"
                    >
                        Upload Image
                    </button>
                </form>
            `
            : `
                <p style="
                    font-size:12px;
                    color:var(--slate-500);
                    margin-top:14px;
                ">
                    Image management is restricted to reviewers and administrators.
                </p>
            `;

        // ==========================================
        // VERSION HISTORY
        // ==========================================

        const versionHistoryHtml = versionsLoadError
            ? `
                <div class="banner banner-error">
                    Unable to load version history:
                    ${escapeHtml(versionsLoadError.message)}
                </div>
            `
            : versions.length
                ? versions.map((version) => {
                    const snapshot = version.snapshot || {};

                    const measurements = Array.isArray(snapshot.measurements)
                        ? snapshot.measurements
                        : [];

                    const historicalMeasurementRows = measurements.map((m) => `
                        <tr>
                            <td>${escapeHtml(m.attribute_id)}</td>
                            <td class="mono">${escapeHtml(m.value)}</td>
                            <td>${escapeHtml(m.tolerance_plus ?? "—")}</td>
                            <td>${escapeHtml(m.tolerance_minus ?? "—")}</td>
                            <td>${escapeHtml(m.notes || "—")}</td>
                        </tr>
                    `).join("");

                    return `
                        <div style="
                            border-left:3px solid var(--blue-500);
                            padding:12px 16px;
                            margin-bottom:16px;
                            background:var(--slate-50);
                            border-radius:var(--radius-md);
                        ">
                            <div style="
                                display:flex;
                                justify-content:space-between;
                                align-items:center;
                                gap:12px;
                                flex-wrap:wrap;
                            ">
                                <div>
                                    <strong style="font-size:15px;">
                                        Version ${escapeHtml(version.version_number)}
                                    </strong>

                                    ${version.version_number === item.current_version
                                        ? `<span class="badge badge-active">Current</span>`
                                        : ""
                                    }
                                </div>

                                <span class="mono">
                                    ${escapeHtml(formatVersionDate(version.created_at))}
                                </span>
                            </div>

                            <div class="grid-2" style="margin-top:12px;">
                                <div>
                                    <div class="stat-label">Changed by</div>
                                    <div>
                                        ${escapeHtml(version.changed_by_name || "Unknown")}
                                    </div>
                                </div>

                                <div>
                                    <div class="stat-label">Source submission</div>
                                    <div class="mono">
                                        ${version.source_submission_id
                                            ? `#${escapeHtml(version.source_submission_id)}`
                                            : "Not recorded"
                                        }
                                    </div>
                                </div>
                            </div>

                            <div style="margin-top:12px;">
                                <div class="stat-label">Reason for change</div>
                                <p style="margin:4px 0;">
                                    ${escapeHtml(version.change_reason || "Initial equipment record")}
                                </p>
                            </div>

                            <details style="margin-top:12px;">
                                <summary style="
                                    cursor:pointer;
                                    font-weight:600;
                                    color:var(--blue-700);
                                ">
                                    View saved version details
                                </summary>

                                <div style="margin-top:12px;">
                                    <div>
                                        <strong>Name:</strong>
                                        ${escapeHtml(snapshot.name || "—")}
                                    </div>

                                    <div>
                                        <strong>Model:</strong>
                                        ${escapeHtml(snapshot.model_number || "—")}
                                    </div>

                                    <div>
                                        <strong>Description:</strong>
                                        ${escapeHtml(snapshot.description || "—")}
                                    </div>

                                    <div class="stat-label" style="
                                        margin-top:14px;
                                        margin-bottom:6px;
                                    ">
                                        Measurements in this version
                                    </div>

                                    <div class="table-wrap">
                                        <table class="data-table">
                                            <thead>
                                                <tr>
                                                    <th>Attribute ID</th>
                                                    <th>Value</th>
                                                    <th>Tolerance (+)</th>
                                                    <th>Tolerance (-)</th>
                                                    <th>Notes</th>
                                                </tr>
                                            </thead>

                                            <tbody>
                                                ${historicalMeasurementRows || `
                                                    <tr>
                                                        <td colspan="5">
                                                            No measurements in this snapshot.
                                                        </td>
                                                    </tr>
                                                `}
                                            </tbody>
                                        </table>
                                    </div>
                                </div>
                            </details>
                        </div>
                    `;
                }).join("")
                : `
                    <div class="state-box">
                        No version snapshots are recorded for this equipment yet.
                    </div>
                `;

        // ==========================================
        // RENDER EQUIPMENT DETAILS
        // ==========================================

        container.innerHTML = `
            <div style="margin-bottom:16px;">
                <button
                    class="btn btn-ghost btn-sm"
                    id="back-to-cat-btn"
                >
                    &larr; Back to Catalogue
                </button>
            </div>

            <div class="page-header">
                <div>
                    <div style="
                        display:flex;
                        align-items:center;
                        gap:10px;
                        flex-wrap:wrap;
                    ">
                        <h1 class="page-title">
                            ${escapeHtml(item.name)}
                        </h1>

                        <span class="badge badge-active">
                            ${escapeHtml(item.status)}
                        </span>

                        <span class="badge badge-muted mono">
                            v${escapeHtml(item.current_version)}
                        </span>
                    </div>

                    <p class="page-subtitle mono" style="margin-top:4px;">
                        Model: ${escapeHtml(item.model_number)}
                    </p>
                </div>

                <div style="display:flex;gap:8px;flex-wrap:wrap;">

                    <div class="equipment-detail-actions">
                        <button
                            class="btn btn-secondary"
                            id="export-equipment-pdf"
                            type="button"
                        >
                            Export PDF
                        </button>

                        <button
                            class="btn btn-secondary"
                            id="request-change-btn"
                            type="button"
                        >
                            Request Change
                        </button>
                    </div>

                    ${canArchive ? `
                        <button
                            type="button"
                            class="btn btn-secondary"
                            id="archive-equipment-btn"
                        >
                            Archive Record
                        </button>
                    ` : ""}

                </div>
            </div>

            ${canArchive ? `
                <div
                    id="archive-equipment-panel"
                    class="card"
                    hidden
                    style="margin-bottom:20px;"
                >
                    <div class="card-body">

                        <h3 style="margin-top:0;">
                            Archive Equipment Record
                        </h3>

                        <p style="font-size:13px;color:var(--slate-600);">
                            This record will be removed from the active catalogue.
                            Its measurements, photographs and version history
                            will be retained.
                        </p>

                        <form id="archive-equipment-form">

                            <div class="field-group">
                                <label for="archive-reason">
                                    Reason for archiving
                                </label>

                                <textarea
                                    id="archive-reason"
                                    class="input"
                                    rows="3"
                                    minlength="10"
                                    maxlength="1000"
                                    placeholder="Explain why this equipment record is being archived..."
                                    required
                                ></textarea>
                            </div>

                            <div style="
                                display:flex;
                                gap:8px;
                                margin-top:14px;
                            ">

                                <button
                                    type="submit"
                                    class="btn btn-secondary"
                                    id="confirm-archive-btn"
                                >
                                    Confirm Archive
                                </button>

                                <button
                                    type="button"
                                    class="btn btn-ghost"
                                    id="cancel-archive-btn"
                                >
                                    Cancel
                                </button>

                            </div>

                        </form>

                    </div>
                </div>
            ` : ""}

            <div class="detail-grid">
                <div class="card">
                    <div class="card-header">
                        <h2 class="card-title">
                            Identification &amp; Classification
                        </h2>
                    </div>

                    <div class="card-body">
                        <dl class="meta-list">
                            <div class="meta-item">
                                <dt>Manufacturer</dt>
                                <dd>
                                    ${escapeHtml(item.manufacturer.name)}
                                </dd>
                            </div>

                            <div class="meta-item">
                                <dt>Category</dt>
                                <dd>
                                    ${escapeHtml(item.equipment_type.name)}
                                    <span class="mono" style="
                                        font-size:11px;
                                        color:var(--slate-500);
                                    ">
                                        (${escapeHtml(item.equipment_type.code)})
                                    </span>
                                </dd>
                            </div>

                            <div class="meta-item">
                                <dt>Record ID</dt>
                                <dd class="mono">
                                    #${escapeHtml(item.id)}
                                </dd>
                            </div>

                            <div class="meta-item">
                                <dt>Current Version</dt>
                                <dd class="mono">
                                    v${escapeHtml(item.current_version)}
                                </dd>
                            </div>
                        </dl>

                        <div style="
                            margin-top:20px;
                            padding-top:16px;
                            border-top:1px solid var(--slate-100);
                        ">
                            <div style="
                                font-size:11px;
                                font-weight:700;
                                text-transform:uppercase;
                                letter-spacing:0.04em;
                                color:var(--slate-500);
                                margin-bottom:6px;
                            ">
                                Description
                            </div>

                            <p style="margin:0;color:var(--slate-700);">
                                ${escapeHtml(item.description || "No technical description provided.")}
                            </p>
                        </div>
                    </div>
                </div>

                <!-- IMAGE GALLERY -->
                <div class="card">
                    <div class="card-header">
                        <h2 class="card-title">Image Gallery</h2>

                        <span class="badge badge-info">
                            ${images.length} image(s)
                        </span>
                    </div>

                    <div class="card-body">
                        ${imagesHtml}
                        ${imageUploadHtml}
                    </div>
                </div>
            </div>

            <!-- MEASUREMENTS -->
            <div class="card">
                <div class="card-header">
                    <h2 class="card-title">
                        Measurements &amp; Technical Specifications
                    </h2>

                    <span class="badge badge-muted">
                        ${item.measurements.length} parameters
                    </span>
                </div>

                <div class="table-wrap">
                    <table class="data-table">
                        <thead>
                            <tr>
                                <th>Parameter</th>
                                <th>Value</th>
                                <th>Unit</th>
                                <th>Tolerance (+)</th>
                                <th>Tolerance (&minus;)</th>
                                <th>Notes</th>
                            </tr>
                        </thead>

                        <tbody>
                            ${measurementRows}
                        </tbody>
                    </table>
                </div>
            </div>

            <!-- VERSION HISTORY -->
            <div class="card" style="margin-top:20px;">
                <div class="card-header">
                    <h2 class="card-title">
                        Equipment Version History
                    </h2>

                    <span class="badge badge-info">
                        ${versions.length} version(s)
                    </span>
                </div>

                <div class="card-body">
                    ${versionHistoryHtml}
                </div>
            </div>
        `;

        // ==========================================
        // NAVIGATION EVENT HANDLERS
        // ==========================================

        container.querySelector("#back-to-cat-btn")
            .addEventListener("click", () => {
                navigate("catalogue");
            });

        container.querySelector("#request-change-btn")
            .addEventListener("click", () => {
                navigate("edit-request", { id: equipmentId });
            });

        // ==========================================
        // EXPORT EQUIPMENT PDF
        // ==========================================

        container.querySelector("#export-equipment-pdf")
            .addEventListener("click", async (event) => {

                const button = event.currentTarget;

                button.disabled = true;
                button.textContent = "Preparing PDF...";

                document.getElementById("equipment-pdf-report")?.remove();

                document.body.insertAdjacentHTML(
                    "beforeend",
                    buildEquipmentPdfReport(item, images)
                );

                const report = document.getElementById("equipment-pdf-report");

                try {
                    // Wait for photographs to load before printing.
                    const reportImages = [...report.querySelectorAll("img")];

                    await Promise.all(
                        reportImages.map((image) => {
                            return new Promise((resolve) => {
                                if (image.complete) {
                                    resolve();
                                    return;
                                }

                                image.addEventListener("load", resolve, { once: true });
                                image.addEventListener("error", resolve, { once: true });

                                window.setTimeout(resolve, 5000);
                            });
                        })
                    );

                    const cleanup = () => {
                        document.body.classList.remove("printing-equipment-pdf");
                        report.remove();
                    };

                    window.addEventListener("afterprint", cleanup, { once: true });

                    // Fallback cleanup for browsers that do not fire afterprint.
                    window.setTimeout(cleanup, 60000);

                    document.body.classList.add("printing-equipment-pdf");

                    window.print();

                } catch (error) {
                    report.remove();
                    document.body.classList.remove("printing-equipment-pdf");

                    window.alert(`Unable to prepare PDF: ${error.message}`);

                } finally {
                    button.disabled = false;
                    button.textContent = "Export PDF";
                }
            });

        // ==========================================
        // EQUIPMENT ARCHIVING
        // ==========================================

        const archiveButton = container.querySelector(
            "#archive-equipment-btn"
        );

        const archivePanel = container.querySelector(
            "#archive-equipment-panel"
        );

        const archiveForm = container.querySelector(
            "#archive-equipment-form"
        );

        if (archiveButton && archivePanel && archiveForm) {

            // Show the archive confirmation form.
            archiveButton.addEventListener("click", () => {
                archivePanel.hidden = false;
                archiveButton.hidden = true;

                container.querySelector("#archive-reason").focus();
            });

            // Cancel archiving.
            container.querySelector(
                "#cancel-archive-btn"
            ).addEventListener("click", () => {

                archiveForm.reset();

                archivePanel.hidden = true;
                archiveButton.hidden = false;
            });

            // Submit archive request.
            archiveForm.addEventListener("submit", async (event) => {

                event.preventDefault();

                const reason = container
                    .querySelector("#archive-reason")
                    .value.trim();

                if (reason.length < 10 || reason.length > 1000) {
                    window.alert(
                        "Please enter an archiving reason between 10 and 1,000 characters."
                    );
                    return;
                }

                const confirmButton = container.querySelector(
                    "#confirm-archive-btn"
                );

                confirmButton.disabled = true;
                confirmButton.textContent = "Archiving...";

                try {

                    await api.archiveEquipment(
                        equipmentId,
                        reason
                    );

                    window.alert(
                        "Equipment record archived successfully."
                    );

                    // Return to the active equipment catalogue.
                    navigate("catalogue");

                } catch (error) {

                    let message = error.message;

                    if (error.status === 401) {
                        message = "Please log in to continue.";
                    } else if (error.status === 403) {
                        message = "Only reviewers and administrators can archive equipment.";
                    } else if (error.status === 404) {
                        message = "Equipment record was not found.";
                    } else if (error.status === 409) {
                        message = "This equipment record has already been archived.";
                    }

                    window.alert(`Archiving failed: ${message}`);

                    confirmButton.disabled = false;
                    confirmButton.textContent = "Confirm Archive";
                }
            });
        }

        // ==========================================
        // IMAGE UPLOAD
        // ==========================================

        const uploadForm = container.querySelector("#image-upload-form");

        if (uploadForm) {
            uploadForm.addEventListener("submit", async (event) => {
                event.preventDefault();

                const fileInput = container.querySelector("#image-file");
                const file = fileInput.files[0];

                if (!file) {
                    window.alert("Please select an image.");
                    return;
                }

                const allowedTypes = [
                    "image/jpeg",
                    "image/png",
                    "image/webp",
                ];

                if (!allowedTypes.includes(file.type)) {
                    window.alert("Please select a JPEG, PNG or WebP image.");
                    return;
                }

                if (file.size <= 0 || file.size > 10 * 1024 * 1024) {
                    window.alert(
                        "Image size must be greater than zero and no more than 10 MB."
                    );
                    return;
                }

                const formData = new FormData();

                formData.append("file", file);

                formData.append(
                    "alt_text",
                    container.querySelector("#image-alt-text").value.trim()
                );

                formData.append(
                    "is_primary",
                    String(
                        uploadForm.querySelector('[name="is_primary"]').checked
                    )
                );

                const button = container.querySelector("#image-upload-btn");

                button.disabled = true;
                button.textContent = "Uploading...";

                try {
                    await api.uploadEquipmentImage(equipmentId, formData);

                    window.alert("Image uploaded successfully.");

                    await renderEquipmentDetails(
                        container,
                        equipmentId,
                        navigate
                    );

                } catch (error) {
                    window.alert(
                        error.status === 403
                            ? "Only reviewers and administrators can upload images."
                            : `Image upload failed: ${error.message}`
                    );

                    button.disabled = false;
                    button.textContent = "Upload Image";
                }
            });
        }

        // ==========================================
        // PRIMARY IMAGE, DELETE, AND REORDER ACTIONS
        // ==========================================

        container.querySelectorAll("[data-image-action]").forEach((button) => {
            button.addEventListener("click", async () => {
                const imageId = Number(button.dataset.imageId);
                const action = button.dataset.imageAction;

                if (action === "delete") {
                    const confirmed = window.confirm(
                        "Are you sure you want to permanently delete this image?"
                    );

                    if (!confirmed) return;
                }

                button.disabled = true;

                try {
                    if (action === "primary") {
                        await api.setPrimaryEquipmentImage(
                            equipmentId,
                            imageId
                        );

                    } else if (action === "delete") {
                        await api.deleteEquipmentImage(
                            equipmentId,
                            imageId
                        );

                    } else if (action === "move-up" || action === "move-down") {
                        const orderedIds = images.map((image) => Number(image.id));

                        const currentIndex = orderedIds.indexOf(imageId);

                        if (currentIndex === -1) {
                            throw new Error("Image was not found in the gallery.");
                        }

                        const targetIndex = action === "move-up"
                            ? currentIndex - 1
                            : currentIndex + 1;

                        if (targetIndex < 0 || targetIndex >= orderedIds.length) {
                            return;
                        }

                        // Swap the selected image with its neighbour.
                        [
                            orderedIds[currentIndex],
                            orderedIds[targetIndex],
                        ] = [
                            orderedIds[targetIndex],
                            orderedIds[currentIndex],
                        ];

                        await api.reorderEquipmentImages(
                            equipmentId,
                            orderedIds
                        );
                    }

                    await renderEquipmentDetails(
                        container,
                        equipmentId,
                        navigate
                    );

                } catch (error) {
                    window.alert(
                        `Image operation failed: ${error.message}`
                    );

                    button.disabled = false;
                }
            });
        });

    } catch (error) {
        const message = error.status === 404
            ? `Equipment record #${equipmentId} was not found.`
            : `Failed to load equipment details: ${error.message}`;

        container.innerHTML = `
            <div style="margin-bottom:16px;">
                <button
                    class="btn btn-ghost btn-sm"
                    id="back-to-cat-btn"
                >
                    &larr; Back to Catalogue
                </button>
            </div>

            <div class="banner banner-error">
                ${escapeHtml(message)}
            </div>
        `;

        container.querySelector("#back-to-cat-btn")
            .addEventListener("click", () => {
                navigate("catalogue");
            });
    }
}