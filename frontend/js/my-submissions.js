import { api, escapeHtml } from "./api.js?v=revision-2";

function statusClass(status) {
    switch (status) {
        case "APPROVED":
            return "badge-active";
        case "REJECTED":
            return "badge-muted";
        case "NEEDS_CHANGES":
            return "badge-warn";
        case "PENDING":
        case "IN_REVIEW":
            return "badge-info";
        default:
            return "badge-muted";
    }
}

function renderReviewHistory(history) {
    if (!Array.isArray(history) || history.length === 0) {
        return `<p style="color:var(--slate-500);font-size:12.5px;">No review decisions recorded yet.</p>`;
    }

    return history.map((review) => `
        <div style="
            border-left:3px solid var(--slate-300);
            padding:8px 12px;
            margin:10px 0;
            background:var(--slate-50);
        ">
            <div style="display:flex;gap:8px;flex-wrap:wrap;align-items:center;">
                <strong>${escapeHtml(review.decision)}</strong>
                <span class="mono" style="color:var(--slate-500);">
                    Revision ${escapeHtml(review.revision_number)}
                </span>
            </div>
            <div style="font-size:12px;color:var(--slate-500);margin-top:3px;">
                Reviewer: ${escapeHtml(review.reviewer_name || "Reviewer")}
                ${review.reviewed_at ? ` · ${escapeHtml(review.reviewed_at)}` : ""}
            </div>
            ${review.comments
                ? `<p style="margin:6px 0 0;">${escapeHtml(review.comments)}</p>`
                : ""}
        </div>
    `).join("");
}

function validateOptionalImages(files) {
    if (files.length > 5) {
        return "You can attach a maximum of 5 photographs.";
    }

    const allowedTypes = [
        "image/jpeg",
        "image/png",
        "image/webp",
    ];

    let totalSize = 0;

    for (const file of files) {
        if (!allowedTypes.includes(file.type) || file.size <= 0) {
            return "Only valid JPEG, PNG and WebP photographs are allowed.";
        }

        if (file.size > 10 * 1024 * 1024) {
            return `${file.name} exceeds the 10 MB file size limit.`;
        }

        totalSize += file.size;
    }

    if (totalSize > 50 * 1024 * 1024) {
        return "The combined photograph size cannot exceed 50 MB.";
    }

    return null;
}

function displaySelectedImages(files, container) {
    container.replaceChildren();

    if (!files.length) {
        container.textContent = "No additional photographs selected.";
        return;
    }

    files.forEach((file) => {
        const row = document.createElement("div");

        row.style.fontSize = "12px";
        row.style.marginTop = "5px";
        row.textContent =
            `${file.name} (${(file.size / 1024 / 1024).toFixed(2)} MB)`;

        container.appendChild(row);
    });
}

export async function renderMySubmissions(container, navigate) {
    container.innerHTML = `
        <div class="state-box">
            <div class="spinner"></div>
            <div>Loading your submissions...</div>
        </div>
    `;

    try {
        const items = await api.getMySubmissions();

        if (!items.length) {
            container.innerHTML = `
                <div class="page-header">
                    <div>
                        <h1 class="page-title">My Submissions</h1>
                        <p class="page-subtitle">Track your equipment submissions and proposed changes.</p>
                    </div>
                    <button class="btn btn-primary" id="new-submission-btn">
                        New Submission
                    </button>
                </div>
                <div class="card">
                    <div class="state-box">
                        You have not submitted any equipment records yet.
                    </div>
                </div>
            `;

            container.querySelector("#new-submission-btn")
                .addEventListener("click", () => navigate("new-submission"));

            return;
        }

        const cards = items.map((item) => {
            const history = renderReviewHistory(item.review_history);

            return `
                <div class="card" style="margin-bottom:18px;">
                    <div class="card-header">
                        <div>
                            <h2 class="card-title">
                                ${escapeHtml(item.equipment_name)}
                            </h2>
                            <div class="mono" style="margin-top:4px;">
                                ${escapeHtml(item.model_number)}
                            </div>
                        </div>

                        <div style="display:flex;gap:8px;flex-wrap:wrap;">
                            <span class="badge badge-muted">
                                ${escapeHtml(item.submission_type)}
                            </span>
                            <span class="badge ${statusClass(item.status)}">
                                ${escapeHtml(item.status)}
                            </span>
                        </div>
                    </div>

                    <div class="card-body">
                        <div class="grid-2">
                            <div>
                                <div class="stat-label">Submission ID</div>
                                <div class="mono">#${escapeHtml(item.id)}</div>
                            </div>
                            <div>
                                <div class="stat-label">Latest Revision</div>
                                <div class="mono">Revision ${escapeHtml(item.revision_number)}</div>
                            </div>
                        </div>

                        ${item.equipment_id
                            ? `<p class="mono" style="margin-top:12px;">Equipment record: #${escapeHtml(item.equipment_id)}</p>`
                            : ""
                        }

                        ${item.submitter_comment
                            ? `
                                <div style="margin-top:14px;">
                                    <div class="stat-label">Latest submission comment</div>
                                    <p style="margin:4px 0;">
                                        ${escapeHtml(item.submitter_comment)}
                                    </p>
                                </div>
                            `
                            : ""
                        }

                        <div style="margin-top:18px;">
                            <div class="stat-label">Review history</div>
                            ${history}
                        </div>

                        ${item.status === "NEEDS_CHANGES"
                            ? `
                                <div style="display:flex;justify-content:flex-end;margin-top:18px;">
                                    <button
                                        class="btn btn-primary revise-submission-btn"
                                        data-id="${escapeHtml(item.id)}">
                                        Revise and Resubmit
                                    </button>
                                </div>
                            `
                            : ""
                        }
                    </div>
                </div>
            `;
        }).join("");

        container.innerHTML = `
            <div class="page-header">
                <div>
                    <h1 class="page-title">My Submissions</h1>
                    <p class="page-subtitle">
                        Track your submissions, revision numbers, and reviewer decisions.
                    </p>
                </div>
                <button class="btn btn-primary" id="new-submission-btn">
                    + New Submission
                </button>
            </div>
            ${cards}
        `;

        container.querySelector("#new-submission-btn")
            .addEventListener("click", () => navigate("new-submission"));

        container.querySelectorAll(".revise-submission-btn")
            .forEach((button) => {
                button.addEventListener("click", () => {
                    const item = items.find(
                        (entry) => String(entry.id) === button.dataset.id
                    );

                    if (item) {
                        renderRevisionForm(container, item, navigate);
                    }
                });
            });

    } catch (error) {
        const message = error.status === 401
            ? "Please sign in to view your submissions."
            : `Unable to load submissions: ${error.message}`;

        container.innerHTML = `
            <div class="banner banner-error">
                ${escapeHtml(message)}
            </div>
        `;
    }
}

async function renderRevisionForm(container, item, navigate) {
    container.innerHTML = `
        <div class="state-box">
            <div class="spinner"></div>
            <div>Preparing your revision form...</div>
        </div>
    `;

    try {
        const [manufacturers, types, attributes] = await Promise.all([
            api.getManufacturers(),
            api.getEquipmentTypes(),
            api.getMeasurementAttributes(),
        ]);

        const proposed = item.proposed_data || {};
        const isEdit = item.submission_type === "EDIT";

        container.innerHTML = `
            <div class="page-header">
                <div>
                    <h1 class="page-title">Revise Submission #${escapeHtml(item.id)}</h1>
                    <p class="page-subtitle">
                        Correct the requested information and submit a new revision.
                    </p>
                </div>
                <span class="badge badge-warn">
                    Revision ${escapeHtml(item.revision_number)} returned for changes
                </span>
            </div>

            <div class="banner banner-info">
                Previous review comments are shown below. Your existing submission
                will remain in the history when you resubmit.
            </div>

            <div class="card" style="margin-bottom:20px;">
                <div class="card-body">
                    ${renderReviewHistory(item.review_history)}
                </div>
            </div>

            <form id="revision-form">
                <div class="card" style="margin-bottom:20px;">
                    <div class="card-header">
                        <h2 class="card-title">Equipment Identification</h2>
                    </div>

                    <div class="card-body">
                        <div class="grid-2" style="margin-bottom:14px;">
                            <div class="field-group">
                                <label>Equipment Name *</label>
                                <input
                                    class="input"
                                    id="revision-name"
                                    required
                                    value="${escapeHtml(proposed.name || "")}"
                                />
                            </div>

                            <div class="field-group">
                                <label>Model Number *</label>
                                <input
                                    class="input mono"
                                    id="revision-model"
                                    required
                                    value="${escapeHtml(proposed.model_number || "")}"
                                />
                            </div>
                        </div>

                        <div class="grid-2" style="margin-bottom:14px;">
                            <div class="field-group">
                                <label>Manufacturer *</label>
                                <select class="select" id="revision-manufacturer" required>
                                    ${manufacturers.map((m) => `
                                        <option
                                            value="${escapeHtml(m.id)}"
                                            ${String(m.id) === String(proposed.manufacturer_id) ? "selected" : ""}
                                        >
                                            ${escapeHtml(m.name)}
                                        </option>
                                    `).join("")}
                                </select>
                            </div>

                            <div class="field-group">
                                <label>Equipment Category *</label>
                                <select class="select" id="revision-type" required>
                                    ${types.map((t) => `
                                        <option
                                            value="${escapeHtml(t.id)}"
                                            ${String(t.id) === String(proposed.equipment_type_id) ? "selected" : ""}
                                        >
                                            ${escapeHtml(t.name)}
                                        </option>
                                    `).join("")}
                                </select>
                            </div>
                        </div>

                        <div class="field-group">
                            <label>Description</label>
                            <textarea
                                class="textarea"
                                id="revision-description"
                                rows="3"
                            >${escapeHtml(proposed.description || "")}</textarea>
                        </div>
                    </div>
                </div>

                <div class="card" style="margin-bottom:20px;">
                    <div class="card-header">
                        <h2 class="card-title">Measurements and Tolerances</h2>
                        <button
                            type="button"
                            class="btn btn-secondary btn-sm"
                            id="add-revision-measurement">
                            + Add Measurement
                        </button>
                    </div>
                    <div class="card-body" id="revision-measurements"></div>
                </div>

                <div class="card" style="margin-bottom:20px;">
                    <div class="card-header">
                        <h2 class="card-title">Additional Photographs (Optional)</h2>
                    </div>

                    <div class="card-body">
                        <div class="field-group">
                            <label for="revision-images">Attach new photographs</label>

                            <input
                                type="file"
                                id="revision-images"
                                class="input"
                                accept="image/jpeg,image/png,image/webp"
                                multiple
                            />

                            <div style="font-size:12px;color:var(--slate-500);margin-top:6px;">
                                Optional. You can attach up to 5 additional photographs.
                                Maximum 10 MB per photograph.
                            </div>
                        </div>

                        <div id="revision-image-list" style="margin-top:12px;">
                            No additional photographs selected.
                        </div>
                    </div>
                </div>

                <div class="card" style="margin-bottom:20px;">
                    <div class="card-header">
                        <h2 class="card-title">Resubmission Comment</h2>
                    </div>
                    <div class="card-body">
                        <div class="field-group">
                            <label>Explain how you addressed the review comments *</label>
                            <textarea
                                class="textarea"
                                id="revision-reason"
                                rows="3"
                                maxlength="1000"
                                required
                                placeholder="Describe the corrections made..."
                            ></textarea>
                        </div>
                    </div>
                </div>

                <div style="display:flex;justify-content:flex-end;gap:10px;">
                    <button type="button" class="btn btn-secondary" id="cancel-revision">
                        Cancel
                    </button>
                    <button type="submit" class="btn btn-primary" id="submit-revision">
                        Submit Revision
                    </button>
                </div>
            </form>
        `;

        const list = container.querySelector("#revision-measurements");

        const revisionImageInput =
            container.querySelector("#revision-images");

        const revisionImageList =
            container.querySelector("#revision-image-list");

        revisionImageInput.addEventListener("change", () => {
            displaySelectedImages(
                Array.from(revisionImageInput.files || []),
                revisionImageList
            );
        });

        function addMeasurementRow(measurement = {}) {
            const row = document.createElement("div");
            row.className = "measurement-row";

            row.innerHTML = `
                <div class="field-group" style="min-width:0;">
                    <label>Attribute</label>
                    <select class="select revision-attribute" required>
                        ${attributes.map((a) => `
                            <option
                                value="${escapeHtml(a.id)}"
                                data-unit="${escapeHtml(a.canonical_unit_symbol)}"
                                ${String(a.id) === String(measurement.attribute_id) ? "selected" : ""}
                            >
                                ${escapeHtml(a.name)} (${escapeHtml(a.canonical_unit_symbol)})
                            </option>
                        `).join("")}
                    </select>
                </div>

                <div class="field-group" style="min-width:0;">
                    <label>Value (<span class="revision-unit"></span>)</label>
                    <input
                        class="input revision-value"
                        type="number"
                        step="any"
                        required
                        value="${escapeHtml(measurement.value ?? "")}"
                    />
                </div>

                <div class="field-group" style="min-width:0;">
                    <label>Tol (+)</label>
                    <input
                        class="input revision-plus"
                        type="number"
                        step="any"
                        value="${escapeHtml(measurement.tolerance_plus ?? "")}"
                    />
                </div>

                <div class="field-group" style="min-width:0;">
                    <label>Tol (-)</label>
                    <input
                        class="input revision-minus"
                        type="number"
                        step="any"
                        value="${escapeHtml(measurement.tolerance_minus ?? "")}"
                    />
                </div>

                <div class="field-group" style="min-width:0;">
                    <label>Notes</label>
                    <input
                        class="input revision-notes"
                        value="${escapeHtml(measurement.notes || "")}"
                    />
                </div>

                <button type="button" class="btn btn-ghost btn-sm remove-revision-row">
                    &times;
                </button>
            `;

            const select = row.querySelector(".revision-attribute");
            const unitLabel = row.querySelector(".revision-unit");

            function updateUnit() {
                unitLabel.textContent =
                    select.options[select.selectedIndex]?.dataset.unit || "";
            }

            select.addEventListener("change", updateUnit);
            updateUnit();

            row.querySelector(".remove-revision-row")
                .addEventListener("click", () => row.remove());

            list.appendChild(row);
        }

        if (Array.isArray(proposed.measurements)) {
            proposed.measurements.forEach(addMeasurementRow);
        }

        if (!list.children.length) {
            addMeasurementRow();
        }

        container.querySelector("#add-revision-measurement")
            .addEventListener("click", () => addMeasurementRow());

        container.querySelector("#cancel-revision")
            .addEventListener("click", () => renderMySubmissions(container, navigate));

        container.querySelector("#revision-form")
            .addEventListener("submit", async (event) => {
                event.preventDefault();

                const rows = [
                    ...list.querySelectorAll(".measurement-row"),
                ];

                const measurements = rows.map((row) => {
                    const optionalNumber = (selector) => {
                        const raw = row.querySelector(selector).value.trim();
                        return raw === "" ? null : Number(raw);
                    };

                    const measurement = {
                        attribute_id: Number(
                            row.querySelector(".revision-attribute").value
                        ),
                        value: Number(
                            row.querySelector(".revision-value").value
                        ),
                        notes: row.querySelector(".revision-notes").value.trim() || null,
                    };

                    const tolerancePlus = optionalNumber(".revision-plus");
                    const toleranceMinus = optionalNumber(".revision-minus");

                    if (tolerancePlus !== null) {
                        measurement.tolerance_plus = tolerancePlus;
                    }

                    if (toleranceMinus !== null) {
                        measurement.tolerance_minus = toleranceMinus;
                    }

                    return measurement;
                });

                if (!measurements.length) {
                    window.alert("Add at least one measurement.");
                    return;
                }

                const payload = {
                    name: container.querySelector("#revision-name").value.trim(),
                    model_number: container.querySelector("#revision-model").value.trim(),
                    manufacturer_id: Number(
                        container.querySelector("#revision-manufacturer").value
                    ),
                    equipment_type_id: Number(
                        container.querySelector("#revision-type").value
                    ),
                    description:
                        container.querySelector("#revision-description").value.trim() || null,
                    measurements,
                    reason: container.querySelector("#revision-reason").value.trim(),
                };

                if (isEdit) {
                    const expectedVersion = Number(proposed.expected_version);

                    if (!Number.isInteger(expectedVersion) || expectedVersion <= 0) {
                        window.alert(
                            "The original equipment version is missing. Please contact the reviewer or submit a fresh change request."
                        );
                        return;
                    }

                    payload.expected_version = expectedVersion;
                }

                const imageFiles = Array.from(
                    revisionImageInput.files || []
                );

                const imageError = validateOptionalImages(imageFiles);

                if (imageError) {
                    window.alert(imageError);
                    return;
                }

                const button = container.querySelector("#submit-revision");

                button.disabled = true;
                button.textContent = "Submitting...";

                try {
                    if (imageFiles.length > 0) {
                        await api.reviseSubmissionWithImages(
                            item.id,
                            payload,
                            imageFiles
                        );
                    } else {
                        await api.reviseSubmission(
                            item.id,
                            payload
                        );
                    }

                    window.alert("Your revised submission has been sent for review.");
                    await renderMySubmissions(container, navigate);

                } catch (error) {
                    window.alert(
                        error.status === 409
                            ? "The equipment version has changed or the submission is no longer awaiting revision. Refresh your submissions."
                            : `Unable to resubmit: ${error.message}`
                    );

                    button.disabled = false;
                    button.textContent = "Submit Revision";
                }
            });

    } catch (error) {
        container.innerHTML = `
            <div class="banner banner-error">
                Unable to prepare the revision form: ${escapeHtml(error.message)}
            </div>
            <button class="btn btn-secondary" id="back-to-submissions">
                Back to My Submissions
            </button>
        `;

        container.querySelector("#back-to-submissions")
            .addEventListener("click", () => renderMySubmissions(container, navigate));
    }
}