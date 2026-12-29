import { api, escapeHtml } from "./api.js?v=submissions-1";

export async function renderSubmissionPrototype(container, navigate) {
    container.innerHTML = `
        <div class="page-header">
            <div>
                <h1 class="page-title">New Equipment Submission</h1>
                <p class="page-subtitle">
                    Submit equipment specifications for review.
                </p>
            </div>
            <span class="badge badge-info">Submission Enabled</span>
        </div>

        <div id="submission-feedback"></div>

        <form id="submission-form">

            <div class="card" style="margin-bottom:20px;">
                <div class="card-header">
                    <h2 class="card-title">1. Equipment Identification</h2>
                </div>

                <div class="card-body">

                    <div class="grid-2" style="margin-bottom:14px;">

                        <div class="field-group">
                            <label for="sub-name">Equipment Name *</label>
                            <input
                                type="text"
                                id="sub-name"
                                class="input"
                                maxlength="200"
                                required
                            />
                        </div>

                        <div class="field-group">
                            <label for="sub-model">Model Number *</label>
                            <input
                                type="text"
                                id="sub-model"
                                class="input mono"
                                maxlength="100"
                                required
                            />
                        </div>

                    </div>

                    <div class="grid-2" style="margin-bottom:14px;">

                        <div class="field-group">
                            <label for="sub-manufacturer">Manufacturer *</label>
                            <select
                                id="sub-manufacturer"
                                class="select"
                                required
                            >
                                <option value="">Select manufacturer...</option>
                            </select>
                        </div>

                        <div class="field-group">
                            <label for="sub-type">Equipment Category *</label>
                            <select
                                id="sub-type"
                                class="select"
                                required
                            >
                                <option value="">Select category...</option>
                            </select>
                        </div>

                    </div>

                    <div class="field-group">
                        <label for="sub-description">Technical Description</label>
                        <textarea
                            id="sub-description"
                            class="textarea"
                            rows="3"
                            maxlength="5000"
                        ></textarea>
                    </div>

                </div>
            </div>

            <div class="card" style="margin-bottom:20px;">

                <div class="card-header">
                    <h2 class="card-title">2. Measurements & Tolerances</h2>

                    <button
                        type="button"
                        class="btn btn-secondary btn-sm"
                        id="add-measurement-btn"
                    >
                        + Add Measurement
                    </button>
                </div>

                <div class="card-body" id="measurements-list">
                    Loading measurement attributes...
                </div>

            </div>

            <div class="card" style="margin-bottom:20px;">
                <div class="card-header">
                    <h2 class="card-title">3. Equipment Photographs</h2>
                </div>

                <div class="card-body">
                    <div class="field-group">
                        <label for="sub-images">
                            Photographs (Optional)
                        </label>

                        <input
                            type="file"
                            id="sub-images"
                            class="input"
                            accept="image/jpeg,image/png,image/webp"
                            multiple
                        />

                        <div style="font-size:12px;color:var(--slate-500);">
                            You may attach up to 5 photographs.
                            Maximum 10 MB per photograph.
                        </div>
                    </div>

                    <div id="sub-image-file-list" style="margin-top:12px;">
                        No photographs selected. Photos are optional.
                    </div>
                </div>
            </div>

            <div style="display:flex;justify-content:flex-end;">

                <button
                    type="submit"
                    class="btn btn-accent"
                    id="submit-equipment-btn"
                >
                    Submit for Review
                </button>

            </div>

        </form>
    `;

    const form = container.querySelector("#submission-form");
    const list = container.querySelector("#measurements-list");
    const feedback = container.querySelector("#submission-feedback");
    const submitButton = container.querySelector("#submit-equipment-btn");

    const imageInput = container.querySelector("#sub-images");

    const imageFileList = container.querySelector(
        "#sub-image-file-list"
    );

    imageInput.addEventListener("change", () => {
        const files = Array.from(imageInput.files || []);

        imageFileList.replaceChildren();

        if (files.length === 0) {
            imageFileList.textContent =
                "No photographs selected. Photos are optional.";
            return;
        }

        files.forEach((file) => {
            const row = document.createElement("div");

            row.textContent =
                `${file.name} (${(file.size / 1024 / 1024).toFixed(2)} MB)`;

            imageFileList.appendChild(row);
        });
    });

    let attributes = [];

    try {
        const user = await api.getCurrentUser();

        if (!user) {
            throw new Error("Please sign in before submitting equipment.");
        }

        const [manufacturers, types, attrs] = await Promise.all([
            api.getManufacturers(),
            api.getEquipmentTypes(),
            api.getMeasurementAttributes()
        ]);

        attributes = attrs;

        const manufacturerSelect =
            container.querySelector("#sub-manufacturer");

        manufacturers.forEach((manufacturer) => {
            const option = document.createElement("option");

            option.value = manufacturer.id;
            option.textContent = manufacturer.name;

            manufacturerSelect.appendChild(option);
        });

        const typeSelect =
            container.querySelector("#sub-type");

        types.forEach((type) => {
            const option = document.createElement("option");

            option.value = type.id;
            option.textContent = `${type.name} (${type.code})`;

            typeSelect.appendChild(option);
        });

        list.innerHTML = "";

        if (attributes.length > 0) {
            addMeasurementRow(list, attributes);
        } else {
            list.textContent = "No measurement attributes are available.";
        }

        container.querySelector("#add-measurement-btn")
            .addEventListener("click", () => {
                if (attributes.length > 0) {
                    addMeasurementRow(list, attributes);
                }
            });

    } catch (error) {
        feedback.innerHTML = `
            <div class="banner banner-error">
                ${escapeHtml(error.message)}
            </div>
        `;

        submitButton.disabled = true;
        return;
    }

    form.addEventListener("submit", async (event) => {
        event.preventDefault();

        feedback.innerHTML = "";

        const measurements = [];

        const rows = list.querySelectorAll(".measurement-row");

        const selectedAttributes = new Set();

        for (const row of rows) {
            const attributeId = Number(
                row.querySelector(".attr-select").value
            );

            const valueInput = row.querySelector(".value-input");
            const plusInput = row.querySelector(".plus-input");
            const minusInput = row.querySelector(".minus-input");
            const notesInput = row.querySelector(".notes-input");

            const value = Number(valueInput.value);

            if (!attributeId || valueInput.value.trim() === "" ||
                !Number.isFinite(value) || value < 0) {

                feedback.innerHTML = `
                    <div class="banner banner-error">
                        Select a measurement attribute and enter a valid value for every row.
                    </div>
                `;

                return;
            }

            if (selectedAttributes.has(attributeId)) {
                feedback.innerHTML = `
                    <div class="banner banner-error">
                        Each measurement attribute can only be added once.
                    </div>
                `;

                return;
            }

            selectedAttributes.add(attributeId);

            const parseOptionalNumber = (input) => {
                if (input.value.trim() === "") {
                    return null;
                }

                const number = Number(input.value);

                if (!Number.isFinite(number) || number < 0) {
                    return undefined;
                }

                return number;
            };

            const tolerancePlus = parseOptionalNumber(plusInput);
            const toleranceMinus = parseOptionalNumber(minusInput);

            if (tolerancePlus === undefined ||
                toleranceMinus === undefined) {

                feedback.innerHTML = `
                    <div class="banner banner-error">
                        Tolerances must be valid non-negative numbers.
                    </div>
                `;

                return;
            }

            measurements.push({
                attribute_id: attributeId,
                value,
                tolerance_plus: tolerancePlus,
                tolerance_minus: toleranceMinus,
                notes: notesInput.value.trim() || null
            });
        }

        if (measurements.length === 0) {
            feedback.innerHTML = `
                <div class="banner banner-error">
                    Please enter at least one measurement.
                </div>
            `;

            return;
        }

        const payload = {
            name: container.querySelector("#sub-name").value.trim(),

            model_number: container.querySelector("#sub-model")
                .value.trim(),

            manufacturer_id: Number(
                container.querySelector("#sub-manufacturer").value
            ),

            equipment_type_id: Number(
                container.querySelector("#sub-type").value
            ),

            description: container.querySelector("#sub-description")
                .value.trim() || null,

            measurements
        };

        const imageFiles = Array.from(imageInput.files || []);

        if (imageFiles.length > 0) {
            if (imageFiles.length > 5) {
                feedback.textContent =
                    "You can attach a maximum of 5 photographs.";
                return;
            }

            const allowedTypes = [
                "image/jpeg",
                "image/png",
                "image/webp",
            ];

            let totalSize = 0;

            for (const file of imageFiles) {
                if (!allowedTypes.includes(file.type)) {
                    feedback.textContent =
                        "Only JPEG, PNG and WebP photographs are allowed.";
                    return;
                }

                if (file.size > 10 * 1024 * 1024) {
                    feedback.textContent =
                        `${file.name} exceeds the 10 MB file size limit.`;
                    return;
                }

                totalSize += file.size;
            }

            if (totalSize > 50 * 1024 * 1024) {
                feedback.textContent =
                    "The combined photograph size cannot exceed 50 MB.";
                return;
            }
        }

        submitButton.disabled = true;
        submitButton.textContent = "Submitting...";

        try {
            let result;

            if (imageFiles.length > 0) {
                result = await api.createSubmissionWithImages(
                    payload,
                    imageFiles
                );
            } else {
                result = await api.createSubmission(payload);
            }

            feedback.innerHTML = `
                <div class="banner banner-info">
                    <div>
                        <strong>Submission successful!</strong>
                        <p>
                            Submission ID: ${result.id}<br>
                            Status: ${escapeHtml(result.status)}<br>
                            Revision: ${result.revision_number}<br>
                            Photographs attached: ${imageFiles.length}
                        </p>
                        Your equipment has been sent for review.
                    </div>
                </div>

                <button
                    type="button"
                    class="btn btn-primary"
                    id="view-my-submissions"
                >
                    View My Submissions
                </button>
            `;

            form.reset();

            imageFileList.textContent =
                "No photographs selected. Photos are optional.";

            list.innerHTML = "";
            addMeasurementRow(list, attributes);

            container.querySelector("#view-my-submissions")
                .addEventListener("click", () => {
                    navigate("my-submissions");
                });

        } catch (error) {
            console.error("Equipment submission failed:", error);

            let message = "Unable to submit equipment. Please try again.";

            if (error.status === 401) {
                message = "Your session has expired. Please sign in again.";
            }

            if (error.status === 400) {
                message = "Some submitted information is invalid. Please check your entries.";
            }

            if (error.status === 413) {
                message = "The photograph upload is too large. Reduce the image sizes and try again.";
            } else if (error.status === 415) {
                message = "Only JPEG, PNG and WebP photographs are supported.";
            }

            feedback.innerHTML = `
                <div class="banner banner-error">
                    ${escapeHtml(message)}
                </div>
            `;

        } finally {
            submitButton.disabled = false;
            submitButton.textContent = "Submit for Review";
        }
    });
}

function addMeasurementRow(list, attributes) {
    const row = document.createElement("div");

    row.className = "measurement-row";

    const options = attributes.map((attribute) => `
        <option
            value="${escapeHtml(attribute.id)}"
            data-unit="${escapeHtml(attribute.canonical_unit_symbol)}"
        >
            ${escapeHtml(attribute.name)}
        </option>
    `).join("");

    row.innerHTML = `
        <div class="field-group">
            <label>Attribute</label>

            <select class="select attr-select" required>
                <option value="">Select...</option>
                ${options}
            </select>
        </div>

        <div class="field-group">
            <label>Value (<span class="unit-label">—</span>)</label>
            <input
                type="number"
                min="0"
                step="any"
                class="input mono value-input"
                required
            />
        </div>

        <div class="field-group">
            <label>Tolerance (+)</label>
            <input
                type="number"
                min="0"
                step="any"
                class="input mono plus-input"
            />
        </div>

        <div class="field-group">
            <label>Tolerance (-)</label>
            <input
                type="number"
                min="0"
                step="any"
                class="input mono minus-input"
            />
        </div>

        <div class="field-group">
            <label>Notes</label>
            <input
                type="text"
                maxlength="1000"
                class="input notes-input"
            />
        </div>

        <button
            type="button"
            class="btn btn-ghost btn-sm remove-row-btn"
            title="Remove measurement"
        >
            &times;
        </button>
    `;

    const select = row.querySelector(".attr-select");

    select.addEventListener("change", () => {
        const selected = select.options[select.selectedIndex];

        row.querySelector(".unit-label").textContent =
            selected.dataset.unit || "—";
    });

    row.querySelector(".remove-row-btn")
        .addEventListener("click", () => row.remove());

    list.appendChild(row);
}