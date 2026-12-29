import { api, escapeHtml } from "./api.js?v=submissions-1";
import { renderDashboard } from "./dashboard.js";
import { renderCatalogue } from "./catalogue.js";
import { renderEquipmentDetails } from "./equipment-details.js?v=images-2";
import { renderSubmissionPrototype } from "./submission.js";
import { renderMySubmissions } from "./my-submissions.js?v=revision-2";
import { renderReviewerQueue } from "./reviewer.js";
import { renderReviewQueue } from "./review.js?v=review-1";
import { renderEditRequest } from "./edit-request.js?v=edit-1";
import { renderAuditLog } from "./audit.js";
import { renderReviewerAccess } from "./reviewer-access.js?v=reviewer-access-1";

console.log("[MeasureHub] app.js has executed");



const contentEl = document.getElementById("app-content");
const breadcrumbEl = document.getElementById("breadcrumb");
const sidebarEl = document.getElementById("sidebar");
const overlayEl = document.getElementById("sidebar-overlay");

const authButton = document.getElementById("auth-button");
const authDialog = document.getElementById("auth-dialog");

console.log("[MeasureHub] Authentication elements:", {
    button: !!authButton,
    dialog: !!authDialog
});

const authForm = document.getElementById("auth-form");
const authName = document.getElementById("auth-name");
const authEmail = document.getElementById("auth-email");
const authPassword = document.getElementById("auth-password");
const authConfirmPassword = document.getElementById("auth-confirm-password");

const authNameGroup = document.getElementById("auth-name-group");
const authConfirmGroup = document.getElementById("auth-confirm-group");

const authFeedback = document.getElementById("auth-feedback");
const authSubmitButton = document.getElementById("auth-submit-btn");

const profileLabel = document.getElementById("profile-label");
const profileAvatar = document.getElementById("profile-avatar");
const profilePill = document.getElementById("profile-pill");

let currentUser = null;
let authMode = "login";

// ==========================================
// AUTHENTICATION UI
// ==========================================

function updateAuthUI(user) {

    currentUser = user;
    const auditNav = document.querySelector(
    '[data-route="admin-audit"]'
);

if (auditNav) {
    auditNav.hidden =
        !user || String(user.role).toUpperCase() !== "ADMIN";
}

// Do not leave an administrator-only page visible after sign-out.
if (
    (!user || String(user.role).toUpperCase() !== "ADMIN") &&
    window.location.hash === "#admin-audit"
) {
    navigate("dashboard");
}

    if (user) {

        profileLabel.textContent = user.name;

        const initials = user.name
            .split(/\s+/)
            .filter(Boolean)
            .slice(0, 2)
            .map(part => part[0].toUpperCase())
            .join("");

        profileAvatar.textContent = initials || "U";

        profilePill.title = `Role: ${user.role}`;

        authButton.textContent = "Sign Out";

    } else {

        profileLabel.textContent = "Guest";

        profileAvatar.textContent = "G";

        profilePill.title = "Not signed in";

        authButton.textContent = "Sign In";
    }
}


function setAuthMode(mode) {
    authMode = mode;

    const registering = mode === "register";

    authNameGroup.hidden = !registering;
    authConfirmGroup.hidden = !registering;

    authName.required = registering;
    authConfirmPassword.required = registering;

    // Registration requires at least 12 characters.
    // Login must still accept existing passwords.
    authPassword.minLength = registering ? 12 : 1;
    authConfirmPassword.minLength = 12;

    // Help the browser password manager choose the correct behavior.
    authPassword.autocomplete = registering
        ? "new-password"
        : "current-password";

    authConfirmPassword.autocomplete = "new-password";

    document.getElementById("auth-title").textContent =
        registering ? "Create Account" : "Welcome Back";

    authSubmitButton.textContent =
        registering ? "Create Account" : "Sign In";

    document.getElementById("login-mode-btn")
        .classList.toggle("active", !registering);

    document.getElementById("register-mode-btn")
        .classList.toggle("active", registering);

    authFeedback.textContent = "";
}


async function loadCurrentUser() {

    try {

        const user = await api.getCurrentUser();

        updateAuthUI(user);

    } catch (error) {

        if (error.status !== 401) {
            console.error("Unable to retrieve current user:", error);
        }

        updateAuthUI(null);
    }
}


// Open login dialog or sign out
authButton.addEventListener("click", async () => {

    console.log("MeasureHub: Authentication button clicked");

    if (currentUser) {
        try {
            await api.logout();
            updateAuthUI(null);
        } catch (error) {
            console.error("Logout failed:", error);
            alert("Unable to sign out. Please try again.");
        }

        return;
    }

    // Open the dialog first
    if (!authDialog.open) {
        authDialog.showModal();
    }

    // Then initialise the login form
    try {
        authForm.reset();
        setAuthMode("login");
    } catch (error) {
        console.error("Login form initialisation failed:", error);
    }
});

const authCloseButton = document.getElementById("auth-close-btn");

authCloseButton.addEventListener("click", () => {
    authDialog.close();
});

// Switch login and registration
document.getElementById("login-mode-btn")
    .addEventListener("click", () => setAuthMode("login"));

document.getElementById("register-mode-btn")
    .addEventListener("click", () => setAuthMode("register"));


// Handle registration and login
authForm.addEventListener("submit", async (event) => {

    event.preventDefault();

    authFeedback.textContent = "";

    const email = authEmail.value.trim();
    const password = authPassword.value;

    authSubmitButton.disabled = true;

    try {

        let user;

        if (authMode === "register") {

            const name = authName.value.trim();

            if (password !== authConfirmPassword.value) {
                throw new Error("Passwords do not match.");
            }

            const passwordCharacterCount = Array.from(password).length;
const passwordByteCount = new TextEncoder().encode(password).length;

if (passwordCharacterCount < 12) {
    throw new Error(
        "Password must contain at least 12 characters."
    );
}

if (passwordByteCount > 1024) {
    throw new Error(
        "Password cannot exceed 1024 bytes."
    );
}

            user = await api.register({
                name,
                email,
                password,
            });

        } else {

            user = await api.login({
                email,
                password,
            });
        }

        updateAuthUI(user);

        authDialog.close();

        authForm.reset();

        // Refresh the current view
        navigate(
            window.location.hash.replace(/^#/, "") || "dashboard"
        );

    } catch (error) {

        console.error("Authentication error:", error);

        if (error.status === 409) {
            authFeedback.textContent =
                "An account with this email already exists.";
        } else if (error.status === 401) {
            authFeedback.textContent =
                "Incorrect email or password.";
        } else {
            authFeedback.textContent =
                error.message || "Authentication failed. Please try again.";
        }

    } finally {

        authSubmitButton.disabled = false;
    }
});

function setActiveNav(route) {
    document.querySelectorAll(".nav-item").forEach((link) => {
        const linkRoute = link.dataset.route;
        link.classList.toggle("active", linkRoute === route || (route === "equipment" && linkRoute === "catalogue"));
    });
}

function closeMobileSidebar() {
    sidebarEl.classList.remove("open");
    overlayEl.classList.remove("open");
}

function renderComingSoon(title, description, requiredEndpoints) {
    contentEl.innerHTML = `
        <div class="page-header">
            <div>
                <h1 class="page-title">${escapeHtml(title)}</h1>
                <p class="page-subtitle">${escapeHtml(description)}</p>
            </div>
            <span class="badge badge-muted">Coming Soon</span>
        </div>
        <div class="card">
            <div class="card-body">
                <p style="margin-top:0;color:var(--slate-700);">
                    This module is planned for a future release and requires additional backend API endpoints before it can be activated.
                </p>
                <div style="font-size:12px;font-weight:700;text-transform:uppercase;color:var(--slate-500);margin-bottom:8px;">Required Future APIs</div>
                <ul style="margin:0;padding-left:20px;color:var(--slate-600);">
                    ${requiredEndpoints.map((ep) => `<li class="mono" style="margin-bottom:4px;">${escapeHtml(ep)}</li>`).join("")}
                </ul>
            </div>
        </div>
    `;
}

function updateRouteHash(hash) {
    if (window.location.hash !== hash) {
        window.history.pushState(null, "", hash);
    }
}

export function navigate(route, params = {}) {
    closeMobileSidebar();
    setActiveNav(route);

    switch (route) {
        case "dashboard":
            breadcrumbEl.textContent = "Overview";
            updateRouteHash("#dashboard");
            renderDashboard(contentEl, navigate);
            break;

        case "catalogue":
            breadcrumbEl.textContent = "Equipment Catalogue";
            updateRouteHash("#catalogue");
            renderCatalogue(contentEl, navigate, params.search || "");
            break;

        case "equipment":
            breadcrumbEl.textContent = `Equipment Catalogue / Record #${params.id}`;
            updateRouteHash("#equipment");
            renderEquipmentDetails(contentEl, params.id, navigate);
            break;

        case "new-submission":
            breadcrumbEl.textContent = "New Submission";
            updateRouteHash("#new-submission");
            renderSubmissionPrototype(contentEl, navigate);
            break;

        case "my-submissions":
            breadcrumbEl.textContent = "My Submissions";
            updateRouteHash("#my-submissions");
            renderMySubmissions(contentEl, navigate);
            break;

        case "review":

    breadcrumbEl.textContent = "Review Queue";

    updateRouteHash("#review");

    renderReviewerAccess(contentEl, async (user) => {
        updateAuthUI(user);
        await renderReviewQueue(contentEl);
    });

    break;
    
        case "edit-request":
            breadcrumbEl.textContent = `Request Change / Equipment #${params.id}`;
            updateRouteHash(`#edit-request/${params.id}`);
            renderEditRequest(contentEl, params.id, navigate);
            break;

        case "admin-audit":
    breadcrumbEl.textContent = "Audit Log";
    updateRouteHash("#admin-audit");

    if (!currentUser || currentUser.role.toUpperCase() !== "ADMIN") {
        contentEl.innerHTML = `
            <div class="banner banner-error">
                Administrator access is required.
            </div>
        `;
        break;
    }

    renderAuditLog(contentEl);
    break;

        default:
            navigate("dashboard");
    }
}

async function checkSystemHealth() {
    const dot = document.querySelector("#system-health-indicator .status-dot");
    const text = document.getElementById("health-status-text");

    try {
        await api.checkHealth();
        const db = await api.checkDbHealth();
        dot.className = "status-dot ok";
        text.textContent = `Online · DB: ${db.database}`;
    } catch {
        dot.className = "status-dot error";
        text.textContent = "Backend unreachable";
    }
}

// Navigation link listeners
document.querySelectorAll(".nav-item").forEach((link) => {
    link.addEventListener("click", (e) => {
        e.preventDefault();
        navigate(link.dataset.route);
    });
});

// Mobile menu toggle
document.getElementById("mobile-menu-btn").addEventListener("click", () => {
    sidebarEl.classList.toggle("open");
    overlayEl.classList.toggle("open");
});

overlayEl.addEventListener("click", closeMobileSidebar);

// Global search redirects to catalogue
document.getElementById("global-search-form").addEventListener("submit", (e) => {
    e.preventDefault();
    const query = document.getElementById("global-search-input").value.trim();
    navigate("catalogue", { search: query });
});

// Initial route resolution
function initFromHash() {
    const editMatch = window.location.hash.match(/^#edit-request\/(\d+)$/);

    if (editMatch) {
        navigate("edit-request", { id: editMatch[1] });
        return;
    }

    const hash = window.location.hash.replace(/^#/, "");
    if (hash.startsWith("equipment/")) {
        const id = hash.split("/")[1];
        navigate("equipment", { id });
    } else if (hash) {
        navigate(hash);
    } else {
        navigate("dashboard");
    }
}

window.addEventListener("popstate", initFromHash);

checkSystemHealth();
loadCurrentUser();
initFromHash();