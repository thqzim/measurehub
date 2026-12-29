function escapeHtml(value) {
    if (value === null || value === undefined) return "";

    return String(value)
        .replace(/&/g, "&amp;")
        .replace(/</g, "&lt;")
        .replace(/>/g, "&gt;")
        .replace(/"/g, "&quot;")
        .replace(/'/g, "&#39;");
}

async function requestJson(path, options = {}) {
    const response = await fetch(path, {
        method: options.method || "GET",
        credentials: "same-origin",
        headers: {
            Accept: "application/json",
            ...(options.body ? { "Content-Type": "application/json" } : {}),
        },
        body: options.body,
    });

    const raw = await response.text();

    let data = null;

    if (raw) {
        try {
            data = JSON.parse(raw);
        } catch {
            data = raw;
        }
    }

    if (!response.ok) {
        const message =
            typeof data === "string"
                ? data
                : data?.message ||
                  data?.error ||
                  `Request failed (${response.status})`;

        const error = new Error(message);
        error.status = response.status;
        throw error;
    }

    return data;
}

function formatDate(value) {
    if (!value) return "Unknown";

    const date = new Date(value);

    return Number.isNaN(date.getTime())
        ? String(value).replace("T", " ")
        : date.toLocaleString();
}

function formatMeasurement(value, unit) {
    if (value === null || value === undefined || value === "") {
        return "—";
    }

    return `${value}${unit ? ` ${unit}` : ""}`;
}

function getSubmissionData(item) {
    if (typeof item.proposed_data === "string") {
        try {
            return JSON.parse(item.proposed_data);
        } catch {
            return {};
        }
    }

    return item.proposed_data || {};
}

function renderMeasurementRows(measurements, attributes) {
    if (!measurements.length) {
        return `
            <tr>
                <td colspan="5">No measurements submitted.</td>
            </tr>
        `;
    }

    const attributeMap = new Map(
        attributes.map(attribute => [
            Number(attribute.id),
            attribute,
        ])
    );

    return measurements.map(measurement => {
        const attribute = attributeMap.get(
            Number(measurement.attribute_id)
        );

        const name =
            attribute?.name ||
            `Attribute #${measurement.attribute_id}`;

        const unit = attribute?.canonical_unit_symbol || "";

        return `
            <tr>
                <td>${escapeHtml(name)}</td>
                <td class="mono">
                    ${escapeHtml(formatMeasurement(measurement.value, unit))}
                </td>
                <td class="mono">
                    ${escapeHtml(formatMeasurement(measurement.tolerance_plus, unit))}
                </td>
                <td class="mono">
                    ${escapeHtml(formatMeasurement(measurement.tolerance_minus, unit))}
                </td>
                <td>${escapeHtml(measurement.notes || "—")}</td>
            </tr>
        `;
    }).join("");
}

function renderSubmissionCard(item, attributes) {
    const proposed = getSubmissionData(item);
    const measurements = Array.isArray(proposed.measurements)
        ? proposed.measurements
        : [];

    return `
        <article class="card" data-review-card="${escapeHtml(item.id)}"
                 style="margin-bottom:20px;">

            <div class="card-header"
                 style="display:flex;justify-content:space-between;align-items:center;gap:12px;flex-wrap:wrap;">

                <div>
                    <h2 class="card-title">
                        ${escapeHtml(item.equipment_name)}
                    </h2>
                    <div class="mono" style="color:var(--slate-500);font-size:12px;">
                        Model: ${escapeHtml(item.model_number)}
                        &nbsp; | &nbsp;
                        Submission #${escapeHtml(item.id)}
                    </div>
                </div>

                <span class="badge badge-warn">
                    ${escapeHtml(item.status)}
                </span>
            </div>

            <div class="card-body">

                <div class="grid-2" style="margin-bottom:16px;">

                    <div>
                        <div class="stat-label">Manufacturer</div>
                        <strong>${escapeHtml(item.manufacturer_name)}</strong>
                    </div>

                    <div>
                        <div class="stat-label">Equipment Category</div>
                        <strong>${escapeHtml(item.equipment_type_name)}</strong>
                    </div>

                    <div>
                        <div class="stat-label">Submitted By</div>
                        <strong>${escapeHtml(item.submitter_name)}</strong>
                        <div style="font-size:12px;color:var(--slate-500);">
                            ${escapeHtml(item.submitter_email)}
                        </div>
                    </div>

                    <div>
                        <div class="stat-label">Submitted On</div>
                        <strong>${escapeHtml(formatDate(item.submitted_at))}</strong>
                        <div style="font-size:12px;color:var(--slate-500);">
                            Revision ${escapeHtml(item.revision_number)}
                        </div>
                    </div>

                </div>

                <div style="margin-bottom:18px;">
                    <div class="stat-label">Description</div>
                    <p style="margin:4px 0 0;color:var(--slate-700);">
                        ${escapeHtml(proposed.description || "No description provided.")}
                    </p>
                </div>

                <div style="margin-bottom:18px;">
                    <h3 class="card-title" style="margin-bottom:10px;">
                        Proposed Measurements
                    </h3>

                    <div class="table-wrap">
                        <table class="data-table">
                            <thead>
                                <tr>
                                    <th>Parameter</th>
                                    <th>Value</th>
                                    <th>Tolerance (+)</th>
                                    <th>Tolerance (−)</th>
                                    <th>Notes</th>
                                </tr>
                            </thead>

                            <tbody>
                                ${renderMeasurementRows(measurements, attributes)}
                            </tbody>
                        </table>
                    </div>
                </div>

                <div class="field-group" style="margin-bottom:14px;">
                    <label for="review-comments-${escapeHtml(item.id)}">
                        Reviewer Comments
                    </label>

                    <textarea
                        id="review-comments-${escapeHtml(item.id)}"
                        class="input review-comments"
                        rows="3"
                        placeholder="Enter comments. Required when rejecting or requesting changes."
                        style="width:100%;resize:vertical;"
                    ></textarea>
                </div>

                <div class="review-action-status"
                     aria-live="polite"
                     style="margin-bottom:12px;">
                </div>

                <div style="display:flex;justify-content:flex-end;gap:10px;flex-wrap:wrap;">

                    <button type="button"
                            class="btn btn-ghost review-decision-btn"
                            data-decision="REJECTED">
                        Reject
                    </button>

                    <button type="button"
                            class="btn btn-secondary review-decision-btn"
                            data-decision="NEEDS_CHANGES">
                        Request Changes
                    </button>

                    <button type="button"
                            class="btn btn-primary review-decision-btn"
                            data-decision="APPROVED">
                        Approve
                    </button>

                </div>

            </div>
        </article>
    `;
}

function reviewerErrorMessage(error) {
    if (error.status === 401) {
        return "Your session has expired. Please sign in again.";
    }

    if (error.status === 403) {
        return "You do not have permission to access the reviewer queue.";
    }

    if (error.status === 404) {
        return "This submission could not be found.";
    }

    if (error.status === 409) {
        return "This submission has already been reviewed or its status has changed.";
    }

    return error.message || "An unexpected error occurred.";
}

export async function renderReviewerQueue(container, notice = "") {
    container.innerHTML = `
        <div class="state-box">
            <div class="spinner"></div>
            <div>Loading reviewer queue...</div>
        </div>
    `;

    try {
        const [submissions, attributes] = await Promise.all([
            requestJson("/api/review/submissions"),
            requestJson("/api/measurement-attributes").catch(() => []),
        ]);

        if (!Array.isArray(submissions)) {
            throw new Error("Unexpected response from the reviewer API.");
        }

        container.innerHTML = `
            <div class="page-header">
                <div>
                    <h1 class="page-title">Review Queue</h1>
                    <p class="page-subtitle">
                        Review new equipment submissions before they enter the catalogue.
                    </p>
                </div>

                <button class="btn btn-secondary" id="review-refresh-btn">
                    Refresh Queue
                </button>
            </div>

            ${notice ? `
                <div class="banner banner-success" style="margin-bottom:18px;">
                    ${escapeHtml(notice)}
                </div>
            ` : ""}

            <div class="stats-grid" style="margin-bottom:20px;">
                <div class="stat-card">
                    <div class="stat-label">Pending Reviews</div>
                    <div class="stat-value">${submissions.length}</div>
                    <div class="stat-meta">Awaiting reviewer decision</div>
                </div>
            </div>

            <div id="review-queue-list">
                ${
                    submissions.length
                        ? submissions.map(item =>
                            renderSubmissionCard(item, attributes)
                          ).join("")
                        : `
                            <div class="card">
                                <div class="card-body">
                                    <div class="state-box">
                                        <strong>No pending submissions.</strong>
                                        <div>All submitted equipment records have been reviewed.</div>
                                    </div>
                                </div>
                            </div>
                        `
                }
            </div>
        `;

        container.querySelector("#review-refresh-btn")
            .addEventListener("click", () => {
                renderReviewerQueue(container);
            });

        container.querySelectorAll(".review-decision-btn")
            .forEach(button => {
                button.addEventListener("click", () => {
                    handleReviewDecision(button, container);
                });
            });

    } catch (error) {
        container.innerHTML = `
            <div class="page-header">
                <div>
                    <h1 class="page-title">Review Queue</h1>
                    <p class="page-subtitle">
                        Review new equipment submissions.
                    </p>
                </div>
                <button class="btn btn-secondary" id="review-refresh-btn">
                    Try Again
                </button>
            </div>

            <div class="banner banner-error">
                ${escapeHtml(reviewerErrorMessage(error))}
            </div>
        `;

        container.querySelector("#review-refresh-btn")
            .addEventListener("click", () => {
                renderReviewerQueue(container);
            });
    }
}

async function handleReviewDecision(button, container) {
    const card = button.closest("[data-review-card]");
    const submissionId = card.dataset.reviewCard;
    const decision = button.dataset.decision;

    const comments = card
        .querySelector(".review-comments")
        .value.trim();

    const statusElement = card.querySelector(".review-action-status");

    if (
        (decision === "REJECTED" || decision === "NEEDS_CHANGES") &&
        !comments
    ) {
        statusElement.textContent =
            "Please enter reviewer comments for this decision.";
        statusElement.className = "banner banner-error review-action-status";
        return;
    }

    const buttons = card.querySelectorAll(".review-decision-btn");

    buttons.forEach(item => {
        item.disabled = true;
    });

    statusElement.textContent = "Processing decision...";

    try {
        const result = await requestJson(
            `/api/review/submissions/${encodeURIComponent(submissionId)}/decision`,
            {
                method: "POST",
                body: JSON.stringify({
                    decision,
                    comments: comments || null,
                }),
            }
        );

        let notice;

        if (decision === "APPROVED") {
            notice = result.resulting_equipment_id
                ? `Submission #${submissionId} approved and added to the catalogue as equipment #${result.resulting_equipment_id}.`
                : `Submission #${submissionId} approved successfully.`;
        } else if (decision === "REJECTED") {
            notice = `Submission #${submissionId} rejected.`;
        } else {
            notice = `Changes requested for submission #${submissionId}.`;
        }

        await renderReviewerQueue(container, notice);

    } catch (error) {
        statusElement.textContent = reviewerErrorMessage(error);
        statusElement.className = "banner banner-error review-action-status";

        buttons.forEach(item => {
            item.disabled = false;
        });
    }
}