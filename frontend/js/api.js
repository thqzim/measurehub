const API_BASE = "";

async function sendImageRequest(path, options = {}) {
    const response = await fetch(path, {
        ...options,
        mode: "same-origin",
        credentials: "same-origin",
        headers: {
            Accept: "application/json",
            ...(options.headers || {}),
        },
    });

    const data = await response.json().catch(() => null);

    if (!response.ok) {
        const error = new Error(
            data?.message || `Request failed (${response.status})`
        );

        error.status = response.status;
        throw error;
    }

    return data;
}

async function sendImageJson(path, method) {
    return sendImageRequest(path, {
        method,
    });
}

async function request(path, options = {}) {

    const headers = {
        Accept: "application/json",
        ...options.headers,
    };

    if (options.body) {
        headers["Content-Type"] = "application/json";
    }

    const response = await fetch(`${API_BASE}${path}`, {
        ...options,
        mode: "same-origin",
        credentials: "same-origin",
        headers,
    });

    if (!response.ok) {
        const error = new Error(`Request failed (${response.status})`);
        error.status = response.status;
        throw error;
    }

    // Handle logout response (204 No Content)
    if (response.status === 204) {
        return null;
    }

    return response.json();
}

async function requestJson(path, method, payload) {
    const response = await fetch(path, {
        method,
        mode: "same-origin",
        credentials: "same-origin",
        headers: {
            Accept: "application/json",
            "Content-Type": "application/json",
        },
        body: JSON.stringify(payload),
    });

    const data = response.status === 204
        ? null
        : await response.json().catch(() => null);

    if (!response.ok) {
        const error = new Error(
            data?.message || `Request failed (${response.status})`
        );
        error.status = response.status;
        throw error;
    }

    return data;
}

async function postJson(path, payload) {
    const response = await fetch(path, {
        method: "POST",
        credentials: "same-origin",
        headers: {
            Accept: "application/json",
            "Content-Type": "application/json",
        },
        body: JSON.stringify(payload),
    });

    const data = await response.json().catch(() => null);

    if (!response.ok) {
        const error = new Error(
            data?.message || `Request failed (${response.status})`
        );
        error.status = response.status;
        throw error;
    }

    return data;
}

export const api = {

    // ======================================
    // HEALTH CHECKS
    // ======================================

    checkHealth() {
        return request("/health");
    },

    checkDbHealth() {
        return request("/db-health");
    },

    // ======================================
    // REFERENCE DATA
    // ======================================

    getEquipmentTypes() {
        return request("/api/equipment-types");
    },

    getManufacturers() {
        return request("/api/manufacturers");
    },

    getMeasurementAttributes() {
        return request("/api/measurement-attributes");
    },

    // ======================================
    // EQUIPMENT
    // ======================================

    getEquipmentList({
        search = "",
        manufacturer_id = "",
        equipment_type_id = "",
        page = 1,
        per_page = 10,
    } = {}) {

        const params = new URLSearchParams();

        if (search.trim()) {
            params.set("search", search.trim());
        }

        if (manufacturer_id) {
            params.set("manufacturer_id", manufacturer_id);
        }

        if (equipment_type_id) {
            params.set("equipment_type_id", equipment_type_id);
        }

        params.set("page", String(page));
        params.set("per_page", String(per_page));

        return request(`/api/equipment?${params.toString()}`);
    },

    getEquipmentById(id) {
        return request(
            `/api/equipment/${encodeURIComponent(id)}`
        );
    },

    archiveEquipment(id, reason) {
    return requestJson(
        `/api/equipment/${encodeURIComponent(id)}/archive`,
        "POST",
        { reason }
    );
},

    // ======================================
    // AUTHENTICATION
    // ======================================

    register(payload) {
        return request("/api/auth/register", {
            method: "POST",
            body: JSON.stringify(payload),
        });
    },

    login(payload) {
        return request("/api/auth/login", {
            method: "POST",
            body: JSON.stringify(payload),
        });
    },

    getCurrentUser() {
        return request("/api/auth/me");
    },

    logout() {
        return request("/api/auth/logout", {
            method: "POST",
        });
    },

    createSubmission(payload) {
        return request("/api/submissions", {
            method: "POST",
            body: JSON.stringify(payload),
         });
    },

    createSubmissionWithImages(payload, files) {
    const formData = new FormData();

    formData.append("payload", JSON.stringify(payload));

    files.forEach((file) => {
        formData.append("images", file, file.name);
    });

    return sendImageRequest(
        "/api/submissions/with-images",
        {
            method: "POST",
            body: formData,
        }
    );
},

    getMySubmissions() {
        return request("/api/submissions/mine");
    },

    // ======================================
    // REVIEW
    // ======================================
    getReviewQueue() {
        return request("/api/review/submissions");
    },

    decideSubmission(id, payload) {
        return requestJson(
            `/api/review/submissions/${encodeURIComponent(id)}/decision`,
            "POST",
            payload
        );
    },

    createEditRequest(id, payload) {
        return requestJson(
            `/api/equipment/${encodeURIComponent(id)}/edit-requests`,
            "POST",
            payload
        );
    },

    reviseSubmission(id, payload) {
    return postJson(
        `/api/submissions/${encodeURIComponent(id)}/revisions`,
        payload
        );
    },

    getEquipmentVersions(id) {
        return request(
         `/api/equipment/${encodeURIComponent(id)}/versions`
        );
    },

    getEquipmentImages(id) {
    return request(
        `/api/equipment/${encodeURIComponent(id)}/images`
    );
},

uploadEquipmentImage(id, formData) {
    return sendImageRequest(
        `/api/equipment/${encodeURIComponent(id)}/images`,
        {
            method: "POST",
            body: formData,
        }
    );
},

setPrimaryEquipmentImage(equipmentId, imageId) {
    return sendImageJson(
        `/api/equipment/${encodeURIComponent(equipmentId)}/images/${encodeURIComponent(imageId)}/primary`,
        "PUT"
    );
},

deleteEquipmentImage(equipmentId, imageId) {
    return sendImageJson(
        `/api/equipment/${encodeURIComponent(equipmentId)}/images/${encodeURIComponent(imageId)}`,
        "DELETE"
    );
},

reorderEquipmentImages(equipmentId, imageIds) {
    return sendImageRequest(
        `/api/equipment/${encodeURIComponent(equipmentId)}/images/reorder`,
        {
            method: "PUT",
            headers: {
                "Content-Type": "application/json",
            },
            body: JSON.stringify({
                image_ids: imageIds,
            }),
        }
    );
},

reviseSubmissionWithImages(id, payload, files) {
    const formData = new FormData();

    formData.append("payload", JSON.stringify(payload));

    files.forEach((file) => {
        formData.append("images", file, file.name);
    });

    return sendImageRequest(
        `/api/submissions/${encodeURIComponent(id)}/revisions/with-images`,
        {
            method: "POST",
            body: formData,
        }
    );
},

createEditRequestWithImages(equipmentId, payload, files) {
    const formData = new FormData();

    formData.append("payload", JSON.stringify(payload));

    files.forEach((file) => {
        formData.append("images", file, file.name);
    });

    return sendImageRequest(
        `/api/equipment/${encodeURIComponent(equipmentId)}/edit-requests/with-images`,
        {
            method: "POST",
            body: formData,
        }
    );
},

};

// ==========================================
// HTML ESCAPING
// ==========================================

export function escapeHtml(value) {

    if (value === null || value === undefined) {
        return "";
    }

    return String(value)
        .replace(/&/g, "&amp;")
        .replace(/</g, "&lt;")
        .replace(/>/g, "&gt;")
        .replace(/"/g, "&quot;")
        .replace(/'/g, "&#39;");
}


// ==========================================
// FILE SIZE FORMATTING
// ==========================================

export function formatBytes(bytes) {

    if (!Number.isFinite(bytes) || bytes < 0) {
        return "Unknown size";
    }

    if (bytes < 1024) {
        return `${bytes} B`;
    }

    if (bytes < 1024 * 1024) {
        return `${(bytes / 1024).toFixed(1)} KB`;
    }

    return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}


// ==========================================
// DEBOUNCE
// ==========================================

export function debounce(fn, delay = 250) {

    let timer;

    return (...args) => {

        clearTimeout(timer);

        timer = setTimeout(() => fn(...args), delay);
    };
}

