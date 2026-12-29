import { escapeHtml } from "./api.js";

export async function renderAuditLog(container) {
    let page = 1;
    const perPage = 50;

    let filters = {
        action: "",
        entity_type: "",
        search: "",
    };

    container.innerHTML = `
        <div class="page-header">
            <div>
                <h1 class="page-title">Audit Log</h1>
                <p class="page-subtitle">
                    Administrative history of activity across MeasureHub.
                </p>
            </div>
        </div>

        <div class="card" style="margin-bottom:20px;">
            <div class="card-body">
                <form id="audit-filter-form">
                    <div class="grid-2">
                        <div class="field-group">
                            <label for="audit-action">Action</label>
                            <input
                                id="audit-action"
                                class="input"
                                placeholder="e.g. SUBMISSION_REVIEWED"
                            />
                        </div>

                        <div class="field-group">
                            <label for="audit-entity-type">Entity Type</label>
                            <input
                                id="audit-entity-type"
                                class="input"
                                placeholder="e.g. EQUIPMENT_SUBMISSION"
                            />
                        </div>
                    </div>

                    <div class="field-group" style="margin-top:12px;">
                        <label for="audit-search">Search</label>
                        <input
                            id="audit-search"
                            class="input"
                            placeholder="Search user, email or entity ID..."
                        />
                    </div>

                    <div style="
                        display:flex;
                        gap:10px;
                        justify-content:flex-end;
                        margin-top:16px;
                    ">
                        <button
                            type="button"
                            class="btn btn-secondary"
                            id="audit-reset">
                            Reset
                        </button>

                        <button
                            type="submit"
                            class="btn btn-primary">
                            Apply Filters
                        </button>
                    </div>
                </form>
            </div>
        </div>

        <div id="audit-results">
            <div class="state-box">
                <div class="spinner"></div>
                Loading audit events...
            </div>
        </div>
    `;

    const results = container.querySelector("#audit-results");

    async function loadEvents() {
        results.innerHTML = `
            <div class="state-box">
                <div class="spinner"></div>
                Loading audit events...
            </div>
        `;

        const params = new URLSearchParams({
            page: String(page),
            per_page: String(perPage),
        });

        if (filters.action) {
            params.set("action", filters.action);
        }

        if (filters.entity_type) {
            params.set("entity_type", filters.entity_type);
        }

        if (filters.search) {
            params.set("search", filters.search);
        }

        try {
            const response = await fetch(
                `/api/admin/audit-events?${params.toString()}`,
                {
                    credentials: "same-origin",
                    headers: {
                        Accept: "application/json",
                    },
                }
            );

            if (!response.ok) {
                const error = new Error(
                    response.status === 403
                        ? "Administrator access is required."
                        : response.status === 401
                            ? "Please sign in as an administrator."
                            : `Unable to retrieve audit events (HTTP ${response.status}).`
                );

                error.status = response.status;
                throw error;
            }

            const data = await response.json();

            renderResults(data);

        } catch (error) {
            results.innerHTML = `
                <div class="banner banner-error">
                    ${escapeHtml(error.message)}
                </div>
            `;
        }
    }

    function renderResults(data) {
        const items = data.items || [];

        const totalPages = Math.max(
            1,
            Math.ceil(data.total / data.per_page)
        );

        if (!items.length) {
            results.innerHTML = `
                <div class="card">
                    <div class="state-box">
                        No audit events match your filters.
                    </div>
                </div>
            `;
            return;
        }

        const rows = items.map((item) => {
            const details = JSON.stringify(item.details, null, 2);

            return `
                <tr>
                    <td class="mono">
                        #${escapeHtml(item.id)}
                    </td>

                    <td>
                        <strong>
                            ${escapeHtml(item.action)}
                        </strong>
                        <div style="
                            font-size:11px;
                            color:var(--slate-500);
                            margin-top:3px;
                        ">
                            ${escapeHtml(item.entity_type)}
                        </div>
                    </td>

                    <td>
                        ${escapeHtml(item.actor_name || "Unknown user")}
                        <div style="
                            font-size:11px;
                            color:var(--slate-500);
                        ">
                            ${escapeHtml(item.actor_email || "")}
                        </div>
                    </td>

                    <td class="mono">
                        ${item.entity_id == null
                            ? "—"
                            : `#${escapeHtml(item.entity_id)}`
                        }
                    </td>

                    <td style="min-width:155px;">
                        ${escapeHtml(item.created_at)}
                    </td>

                    <td>
                        <details>
                            <summary style="cursor:pointer;">
                                View details
                            </summary>

                            <pre style="
                                white-space:pre-wrap;
                                overflow-wrap:anywhere;
                                max-width:350px;
                                font-size:11px;
                                background:var(--slate-50);
                                padding:10px;
                                border-radius:6px;
                                margin-top:8px;
                            ">${escapeHtml(details)}</pre>
                        </details>
                    </td>
                </tr>
            `;
        }).join("");

        results.innerHTML = `
            <div class="page-header">
                <div>
                    <h2 class="card-title">Activity History</h2>
                    <p class="page-subtitle">
                        ${data.total} event(s) found.
                        Page ${data.page} of ${totalPages}.
                    </p>
                </div>

                <button
                    class="btn btn-secondary"
                    id="audit-refresh">
                    Refresh
                </button>
            </div>

            <div class="card">
                <div class="table-wrap">
                    <table class="data-table">
                        <thead>
                            <tr>
                                <th>ID</th>
                                <th>Action</th>
                                <th>Performed By</th>
                                <th>Entity ID</th>
                                <th>Date / Time</th>
                                <th>Details</th>
                            </tr>
                        </thead>

                        <tbody>
                            ${rows}
                        </tbody>
                    </table>
                </div>

                <div class="card-body" style="
                    display:flex;
                    justify-content:space-between;
                    align-items:center;
                    gap:12px;
                ">
                    <button
                        class="btn btn-secondary"
                        id="audit-previous"
                        ${page <= 1 ? "disabled" : ""}>
                        Previous
                    </button>

                    <span class="mono">
                        Page ${page} / ${totalPages}
                    </span>

                    <button
                        class="btn btn-secondary"
                        id="audit-next"
                        ${page >= totalPages ? "disabled" : ""}>
                        Next
                    </button>
                </div>
            </div>
        `;

        results.querySelector("#audit-refresh")
            .addEventListener("click", loadEvents);

        results.querySelector("#audit-previous")
            .addEventListener("click", () => {
                if (page > 1) {
                    page--;
                    loadEvents();
                }
            });

        results.querySelector("#audit-next")
            .addEventListener("click", () => {
                if (page < totalPages) {
                    page++;
                    loadEvents();
                }
            });
    }

    container.querySelector("#audit-filter-form")
        .addEventListener("submit", (event) => {
            event.preventDefault();

            filters = {
                action: container.querySelector("#audit-action").value.trim(),
                entity_type: container.querySelector("#audit-entity-type").value.trim(),
                search: container.querySelector("#audit-search").value.trim(),
            };

            page = 1;
            loadEvents();
        });

    container.querySelector("#audit-reset")
        .addEventListener("click", () => {
            container.querySelector("#audit-filter-form").reset();

            filters = {
                action: "",
                entity_type: "",
                search: "",
            };

            page = 1;
            loadEvents();
        });

    await loadEvents();
}