import { api, escapeHtml } from "./api.js";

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

export async function renderEditRequest(container, equipmentId, navigate) {
    container.innerHTML = `
        <div class="state-box">
            <div class="spinner"></div>
            <div>Loading equipment for editing...</div>
        </div>
    `;

    try {
        const [item, manufacturers, types, attributes] = await Promise.all([
            api.getEquipmentById(equipmentId),
            api.getManufacturers(),
            api.getEquipmentTypes(),
            api.getMeasurementAttributes(),
        ]);

        const manufacturerId =
            item.manufacturer.id ??
            manufacturers.find(m => m.name === item.manufacturer.name)?.id;

        const equipmentTypeId =
            item.equipment_type.id ??
            types.find(t => t.name === item.equipment_type.name)?.id;

        function addMeasurementRow(measurement = {}) {
            const row = document.createElement("div");
            row.className = "measurement-row";

            const options = attributes.map((a) => `
                <option
                    value="${escapeHtml(a.id)}"
                    data-unit="${escapeHtml(a.canonical_unit_symbol)}"
                    ${String(a.id) === String(measurement.attribute_id) ? "selected" : ""}
                >
                    ${escapeHtml(a.name)} (${escapeHtml(a.canonical_unit_symbol)})
                </option>
            `).join("");

            row.innerHTML = `
                <div class="field-group" style="min-width:0;">
                    <label>Attribute</label>
                    <select class="select attr-select" required>
                        ${options}
                    </select>
                </div>

                <div class="field-group" style="min-width:0;">
                    <label>Value (<span class="unit-label"></span>)</label>
                    <input
                        type="number"
                        step="any"
                        class="input value-input"
                        value="${escapeHtml(measurement.value ?? "")}"
                        required
                    />
                </div>

                <div class="field-group" style="min-width:0;">
                    <label>Tol (+)</label>
                    <input
                        type="number"
                        step="any"
                        class="input plus-input"
                        value="${escapeHtml(measurement.tolerance_plus ?? "")}"
                    />
                </div>

                <div class="field-group" style="min-width:0;">
                    <label>Tol (-)</label>
                    <input
                        type="number"
                        step="any"
                        class="input minus-input"
                        value="${escapeHtml(measurement.tolerance_minus ?? "")}"
                    />
                </div>

                <div class="field-group" style="min-width:0;">
                    <label>Notes</label>
                    <input
                        type="text"
                        class="input notes-input"
                        value="${escapeHtml(measurement.notes ?? "")}"
                    />
                </div>

                <button type="button" class="btn btn-ghost btn-sm remove-row">
                    &times;
                </button>
            `;

            const select = row.querySelector(".attr-select");
            const unitLabel = row.querySelector(".unit-label");

            function updateUnit() {
                unitLabel.textContent =
                    select.options[select.selectedIndex]?.dataset.unit || "";
            }

            select.addEventListener("change", updateUnit);
            updateUnit();

            row.querySelector(".remove-row").addEventListener("click", () => {
                row.remove();
            });

            container.querySelector("#edit-measurements").appendChild(row);
        }

        container.innerHTML = `
            <div class="page-header">
                <div>
                    <h1 class="page-title">Request Equipment Change</h1>
                    <p class="page-subtitle">
                        Propose an updated version of the equipment record.
                        Changes will not become active until approved.
                    </p>
                </div>
                <span class="badge badge-info">
                    Current version: v${escapeHtml(item.current_version)}
                </span>
            </div>

            <div class="banner banner-info">
                You are proposing changes to equipment record #${escapeHtml(item.id)}.
                The existing approved record will remain unchanged until a reviewer approves this request.
            </div>

            <form id="edit-request-form">
                <div class="card" style="margin-bottom:20px;">
                    <div class="card-header">
                        <h2 class="card-title">Equipment Identification</h2>
                    </div>

                    <div class="card-body">
                        <div class="grid-2" style="margin-bottom:14px;">
                            <div class="field-group">
                                <label>Equipment Name</label>
                                <input
                                    id="edit-name"
                                    class="input"
                                    value="${escapeHtml(item.name)}"
                                    required
                                />
                            </div>

                            <div class="field-group">
                                <label>Model Number</label>
                                <input
                                    id="edit-model"
                                    class="input mono"
                                    value="${escapeHtml(item.model_number)}"
                                    required
                                />
                            </div>
                        </div>

                        <div class="grid-2" style="margin-bottom:14px;">
                            <div class="field-group">
                                <label>Manufacturer</label>
                                <select id="edit-manufacturer" class="select" required>
                                    ${manufacturers.map(m => `
                                        <option
                                            value="${escapeHtml(m.id)}"
                                            ${String(m.id) === String(manufacturerId) ? "selected" : ""}
                                        >
                                            ${escapeHtml(m.name)}
                                        </option>
                                    `).join("")}
                                </select>
                            </div>

                            <div class="field-group">
                                <label>Equipment Category</label>
                                <select id="edit-type" class="select" required>
                                    ${types.map(t => `
                                        <option
                                            value="${escapeHtml(t.id)}"
                                            ${String(t.id) === String(equipmentTypeId) ? "selected" : ""}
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
                                id="edit-description"
                                class="textarea"
                                rows="3"
                            >${escapeHtml(item.description || "")}</textarea>
                        </div>
                    </div>
                </div>

                <div class="card" style="margin-bottom:20px;">
                    <div class="card-header">
                        <h2 class="card-title">Measurements and Tolerances</h2>
                        <button
                            type="button"
                            class="btn btn-secondary btn-sm"
                            id="add-edit-measurement">
                            + Add Measurement
                        </button>
                    </div>

                    <div class="card-body" id="edit-measurements"></div>
                </div>

                <div class="card" style="margin-bottom:20px;">
                    <div class="card-header">
                        <h2 class="card-title">Additional Photographs</h2>
                    </div>

                    <div class="card-body">
                        <div class="field-group">
                            <label for="edit-images">Attach new photographs</label>

                            <input
                                type="file"
                                id="edit-images"
                                class="input"
                                accept="image/jpeg,image/png,image/webp"
                                multiple
                            />

                            <div style="font-size:12px;color:var(--slate-500);margin-top:6px;">
                                Attach up to 5 photographs.
                                Maximum 10 MB per photograph.
                            </div>
                        </div>

                        <div id="edit-image-list" style="margin-top:12px;">
                            No additional photographs selected.
                        </div>
                    </div>
                </div>

                <div class="card" style="margin-bottom:20px;">
                    <div class="card-header">
                        <h2 class="card-title">Reason for Change</h2>
                    </div>
                    <div class="card-body">
                        <div class="field-group">
                            <label>Explain why this equipment record needs updating</label>
                            <textarea
                                id="edit-reason"
                                class="textarea"
                                rows="3"
                                maxlength="1000"
                                required
                                placeholder="Explain the proposed correction or improvement..."
                            ></textarea>
                        </div>
                    </div>
                </div>

                <div style="display:flex;justify-content:flex-end;gap:12px;">
                    <button type="button" class="btn btn-secondary" id="cancel-edit">
                        Cancel
                    </button>
                    <button type="submit" class="btn btn-primary" id="submit-edit">
                        Submit Change Request
                    </button>
                </div>
            </form>
        `;

        const measurementsContainer = container.querySelector("#edit-measurements");

        const editImageInput =
            container.querySelector("#edit-images");

        const editImageList =
            container.querySelector("#edit-image-list");

        editImageInput.addEventListener("change", () => {
            displaySelectedImages(
                Array.from(editImageInput.files || []),
                editImageList
            );
        });

        if (item.measurements.length) {
            item.measurements.forEach(addMeasurementRow);
        } else {
            addMeasurementRow();
        }

        container.querySelector("#add-edit-measurement")
            .addEventListener("click", () => addMeasurementRow());

        container.querySelector("#cancel-edit")
            .addEventListener("click", () => navigate("equipment", { id: equipmentId }));

        container.querySelector("#edit-request-form")
            .addEventListener("submit", async (event) => {
                event.preventDefault();

                const rows = [
                    ...measurementsContainer.querySelectorAll(".measurement-row"),
                ];

                const measurements = rows.map((row) => {
                    const optionalNumber = (selector) => {
                        const value = row.querySelector(selector).value.trim();
                        return value === "" ? null : Number(value);
                    };

                    return {
                        attribute_id: Number(row.querySelector(".attr-select").value),
                        value: Number(row.querySelector(".value-input").value),
                        tolerance_plus: optionalNumber(".plus-input"),
                        tolerance_minus: optionalNumber(".minus-input"),
                        notes: row.querySelector(".notes-input").value.trim() || null,
                    };
                });

                if (!measurements.length) {
                    window.alert("Add at least one measurement.");
                    return;
                }

                const payload = {
                    name: container.querySelector("#edit-name").value.trim(),
                    model_number: container.querySelector("#edit-model").value.trim(),
                    manufacturer_id: Number(
                        container.querySelector("#edit-manufacturer").value
                    ),
                    equipment_type_id: Number(
                        container.querySelector("#edit-type").value
                    ),
                    description:
                        container.querySelector("#edit-description").value.trim() || null,
                    measurements,
                    expected_version: Number(item.current_version),
                    reason: container.querySelector("#edit-reason").value.trim(),
                };

                const imageFiles = Array.from(
                    editImageInput.files || []
                );

                const imageError = validateOptionalImages(imageFiles);

                if (imageError) {
                    window.alert(imageError);
                    return;
                }

                const submitButton = container.querySelector("#submit-edit");
                submitButton.disabled = true;
                submitButton.textContent = "Submitting...";

                try {
                    if (imageFiles.length > 0) {
                        await api.createEditRequestWithImages(
                            equipmentId,
                            payload,
                            imageFiles
                        );
                    } else {
                        await api.createEditRequest(
                            equipmentId,
                            payload
                        );
                    }

                    container.innerHTML = `
                        <div class="card">
                            <div class="card-body" style="text-align:center;padding:40px;">
                                <h2>Change request submitted</h2>
                                <p>
                                    Your proposed changes have been sent for review.
                                    The approved equipment record has not been changed yet.
                                </p>
                                <button class="btn btn-primary" id="view-my-submissions">
                                    View My Submissions
                                </button>
                            </div>
                        </div>
                    `;

                    container.querySelector("#view-my-submissions")
                        .addEventListener("click", () => navigate("my-submissions"));

                } catch (error) {
                    window.alert(
                        error.status === 409
                            ? "This equipment has changed or already has an open edit request. Reload the equipment record and try again."
                            : `Unable to submit change request: ${error.message}`
                    );

                    submitButton.disabled = false;
                    submitButton.textContent = "Submit Change Request";
                }
            });

    } catch (error) {
        container.innerHTML = `
            <div class="banner banner-error">
                Unable to load the equipment edit form: ${escapeHtml(error.message)}
            </div>
        `;
    }
}