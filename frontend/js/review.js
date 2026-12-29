import { api, escapeHtml } from "./api.js";

async function loadSubmissionImages(target, submissionId) {
    try {
        const response = await fetch(
            `/api/review/submissions/${encodeURIComponent(submissionId)}/images`,
            {
                method: "GET",
                credentials: "same-origin",
                headers: {
                    Accept: "application/json",
                },
            }
        );

        if (!response.ok) {
            throw new Error(`HTTP ${response.status}`);
        }

        const result = await response.json();

        // Supports either an array response or an object containing images.
        const images = Array.isArray(result)
            ? result
            : Array.isArray(result.images)
                ? result.images
                : Array.isArray(result.items)
                    ? result.items
                    : [];

        if (!images.length) {
            target.textContent = "No photographs attached to this submission.";
            return;
        }

        const imageHtml = images.map((photo) => {
            const imageId = photo.id ?? photo.image_id;

            if (imageId == null) {
                return "";
            }

            const filename =
                photo.original_filename ||
                photo.filename ||
                "Equipment photograph";

            const fileUrl =
                `/api/review/submissions/${encodeURIComponent(submissionId)}` +
                `/images/${encodeURIComponent(imageId)}/file`;

            return `
                <div style="
                    width:160px;
                    margin:4px;
                ">
                    <a
                        href="${escapeHtml(fileUrl)}"
                        target="_blank"
                        rel="noopener noreferrer"
                    >
                        <img
                            src="${escapeHtml(fileUrl)}"
                            alt="${escapeHtml(filename)}"
                            loading="lazy"
                            style="
                                width:160px;
                                height:120px;
                                object-fit:cover;
                                border-radius:8px;
                                border:1px solid var(--slate-200);
                            "
                        />
                    </a>

                    <div style="
                        font-size:12px;
                        margin-top:6px;
                        overflow-wrap:anywhere;
                        color:var(--slate-600);
                    ">
                        ${escapeHtml(filename)}
                    </div>
                </div>
            `;
        }).join("");

        target.innerHTML = `
            <div style="
                display:flex;
                flex-wrap:wrap;
                gap:12px;
                margin-top:10px;
            ">
                ${imageHtml}
            </div>
        `;

        if (!target.querySelector("img")) {
            target.textContent = "No photographs available.";
        }

    } catch (error) {
        console.error(
            `Unable to load photographs for submission ${submissionId}:`,
            error
        );

        target.textContent = "Unable to load submitted photographs.";
    }
}

export async function renderReviewQueue(container) {
    container.innerHTML = `
        <div class="state-box">
            <div class="spinner"></div>
            <div>Loading review queue...</div>
        </div>
    `;

    try {
        const items = await api.getReviewQueue();

        if (!items.length) {
            container.innerHTML = `
                <div class="page-header">
                    <div>
                        <h1 class="page-title">Review Queue</h1>
                        <p class="page-subtitle">
                            Review new equipment submissions and proposed changes.
                        </p>
                    </div>
                </div>

                <div class="card">
                    <div class="state-box">
                        There are no submissions awaiting review.
                    </div>
                </div>
            `;
            return;
        }

        const cards = items.map((item) => {
            const proposed = item.proposed_data || {};

            const measurements = Array.isArray(proposed.measurements)
                ? proposed.measurements
                : [];

            const measurementRows = measurements.map((m) => `
                <tr>
                    <td>${escapeHtml(m.attribute_id)}</td>
                    <td class="mono">${escapeHtml(m.value)}</td>
                    <td>${escapeHtml(m.tolerance_plus ?? "—")}</td>
                    <td>${escapeHtml(m.tolerance_minus ?? "—")}</td>
                    <td>${escapeHtml(m.notes || "—")}</td>
                </tr>
            `).join("");

            return `
                <div class="card review-card" style="margin-bottom:20px;">
                    <div class="card-header">
                        <div>
                            <h2 class="card-title">
                                ${escapeHtml(item.equipment_name)}
                            </h2>

                            <div class="page-subtitle mono">
                                ${escapeHtml(item.model_number)}
                            </div>
                        </div>

                        <div style="
                            display:flex;
                            gap:8px;
                            flex-wrap:wrap;
                        ">
                            <span class="badge badge-info">
                                ${escapeHtml(item.submission_type)}
                            </span>

                            <span class="badge badge-warn">
                                ${escapeHtml(item.status)}
                            </span>
                        </div>
                    </div>

                    <div class="card-body">
                        <div class="grid-2" style="margin-bottom:16px;">
                            <div>
                                <div class="stat-label">Submitted by</div>
                                <div>${escapeHtml(item.submitter_name)}</div>

                                <div style="
                                    font-size:12px;
                                    color:var(--slate-500);
                                ">
                                    ${escapeHtml(item.submitter_email)}
                                </div>
                            </div>

                            <div>
                                <div class="stat-label">Classification</div>

                                <div>
                                    ${escapeHtml(
                                        item.manufacturer_name ||
                                        "Unknown manufacturer"
                                    )}
                                </div>

                                <div style="
                                    font-size:12px;
                                    color:var(--slate-500);
                                ">
                                    ${escapeHtml(
                                        item.equipment_type_name ||
                                        "Unknown category"
                                    )}
                                </div>
                            </div>
                        </div>

                        ${item.equipment_id
                            ? `<p class="mono">
                                Existing equipment record:
                                #${escapeHtml(item.equipment_id)}
                               </p>`
                            : ""
                        }

                        ${item.submitter_comment
                            ? `<div class="banner banner-info">
                                <div>
                                    <strong>Submitter's reason:</strong>
                                    ${escapeHtml(item.submitter_comment)}
                                </div>
                               </div>`
                            : ""
                        }

                        <div style="margin-bottom:16px;">
                            <div class="stat-label">Description</div>

                            <p style="margin:4px 0;">
                                ${escapeHtml(
                                    proposed.description ||
                                    "No description provided."
                                )}
                            </p>
                        </div>

                        <div style="margin-bottom:20px;">
                            <div class="stat-label">
                                Submitted equipment photographs
                            </div>

                            <div
                                data-submission-images="${escapeHtml(item.id)}"
                                style="margin-top:8px;"
                            >
                                Loading photographs...
                            </div>
                        </div>

                        <div class="stat-label" style="margin-bottom:8px;">
                            Proposed measurements
                        </div>

                        <div class="table-wrap">
                            <table class="data-table">
                                <thead>
                                    <tr>
                                        <th>Attribute ID</th>
                                        <th>Value</th>
                                        <th>Tol (+)</th>
                                        <th>Tol (-)</th>
                                        <th>Notes</th>
                                    </tr>
                                </thead>

                                <tbody>
                                    ${measurementRows || `
                                        <tr>
                                            <td colspan="5">
                                                No measurements supplied.
                                            </td>
                                        </tr>
                                    `}
                                </tbody>
                            </table>
                        </div>

                        <div style="
                            display:flex;
                            gap:10px;
                            justify-content:flex-end;
                            margin-top:20px;
                            flex-wrap:wrap;
                        ">
                            <button
                                class="btn btn-secondary"
                                data-id="${escapeHtml(item.id)}"
                                data-decision="NEEDS_CHANGES">
                                Request Changes
                            </button>

                            <button
                                class="btn btn-secondary"
                                data-id="${escapeHtml(item.id)}"
                                data-decision="REJECTED">
                                Reject
                            </button>

                            <button
                                class="btn btn-primary"
                                data-id="${escapeHtml(item.id)}"
                                data-decision="APPROVED">
                                Approve
                            </button>
                        </div>
                    </div>
                </div>
            `;
        }).join("");

        container.innerHTML = `
            <div class="page-header">
                <div>
                    <h1 class="page-title">Review Queue</h1>

                    <p class="page-subtitle">
                        ${items.length} submission(s) awaiting your decision.
                    </p>
                </div>

                <button class="btn btn-secondary" id="refresh-review-btn">
                    Refresh
                </button>
            </div>

            ${cards}
        `;

        // Load each submission's photographs.
        container
            .querySelectorAll("[data-submission-images]")
            .forEach((gallery) => {
                const submissionId = gallery.dataset.submissionImages;

                loadSubmissionImages(gallery, submissionId);
            });

        container
            .querySelector("#refresh-review-btn")
            .addEventListener("click", () => renderReviewQueue(container));

        container.onclick = async (event) => {
            const button = event.target.closest("button[data-decision]");

            if (!button) return;

            const id = button.dataset.id;
            const decision = button.dataset.decision;

            let comments = null;

            if (decision !== "APPROVED") {
                comments = window.prompt(
                    decision === "REJECTED"
                        ? "Enter the reason for rejection:"
                        : "Explain what changes are required:"
                );

                if (comments === null) return;

                if (!comments.trim()) {
                    window.alert(
                        "Comments are required for this decision."
                    );
                    return;
                }
            }

            button.disabled = true;

            try {
                await api.decideSubmission(id, {
                    decision,
                    comments,
                });

                window.alert(
                    `Submission ${decision.toLowerCase()} successfully.`
                );

                await renderReviewQueue(container);

            } catch (error) {
                window.alert(
                    error.status === 409
                        ? "This submission or equipment record has changed. Refresh the queue and review it again."
                        : `Review failed: ${error.message}`
                );

                button.disabled = false;
            }
        };

    } catch (error) {
        const message = error.status === 403
            ? "You do not have reviewer permissions. Sign in with a REVIEWER or ADMIN account."
            : `Unable to load review queue: ${error.message}`;

        container.innerHTML = `
            <div class="banner banner-error">
                ${escapeHtml(message)}
            </div>
        `;
    }
}