async function requestJson(path, options = {}) {
    const response = await fetch(path, {
        method: options.method || "GET",
        credentials: "same-origin",
        headers: {
            Accept: "application/json",
            ...(options.body ? {
                "Content-Type": "application/json"
            } : {}),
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
        const error = new Error(
            typeof data === "string"
                ? data
                : data?.message ||
                  `Request failed (${response.status})`
        );

        error.status = response.status;
        throw error;
    }

    return data;
}


// ==========================================
// SIGN-IN REQUIRED
// ==========================================

function renderSignInRequired(container) {
    container.innerHTML = `
        <div class="page-header">
            <div>
                <h1 class="page-title">Review Queue</h1>
                <p class="page-subtitle">
                    Sign in to activate reviewer access.
                </p>
            </div>
        </div>

        <div class="card">
            <div class="card-body">
                <h2 class="card-title">Sign in required</h2>

                <p>
                    You need an account before activating reviewer privileges.
                </p>

                <button
                    type="button"
                    class="btn btn-primary"
                    id="reviewer-sign-in-btn"
                >
                    Sign In
                </button>
            </div>
        </div>
    `;

    container.querySelector("#reviewer-sign-in-btn")
        .addEventListener("click", () => {
            document.getElementById("auth-button")?.click();
        });
}


// ==========================================
// ERROR MESSAGES
// ==========================================

function activationErrorMessage(error) {
    if (error.status === 401) {
        return "Your session has expired. Please sign in again.";
    }

    if (error.status === 403) {
        return "The reviewer access code is incorrect.";
    }

    if (error.status === 409) {
        return "Your account role has changed. Refresh and try again.";
    }

    if (error.status === 429) {
        return "Too many attempts. Please try again later.";
    }

    return error.message || "Unable to activate reviewer access.";
}


// ==========================================
// REVIEWER ACTIVATION FORM
// ==========================================

function renderActivationForm(container, onActivated) {
    container.innerHTML = `
        <div class="page-header">
            <div>
                <h1 class="page-title">Review Queue</h1>
                <p class="page-subtitle">
                    Reviewer access is required to review equipment submissions.
                </p>
            </div>
        </div>

        <div class="card">
            <div class="card-body">
                <h2 class="card-title">
                    Activate Reviewer Access
                </h2>

                <p>
                    Enter the public demonstration code listed in
                    the project's README.md file.
                </p>

                <p style="font-size:13px;color:var(--slate-500);">
                    This code grants reviewer permissions only.
                    It does not grant administrator access.
                </p>

                <form id="reviewer-access-form">
                    <div class="field-group" style="margin-bottom:16px;">
                        <label for="reviewer-access-code">
                            Reviewer Access Code
                        </label>

                        <input
                            type="password"
                            class="input"
                            id="reviewer-access-code"
                            maxlength="256"
                            autocomplete="off"
                            required
                            style="width:100%;"
                            placeholder="Enter reviewer access code"
                        />
                    </div>

                    <div
                        id="reviewer-access-feedback"
                        role="status"
                        aria-live="polite"
                        style="margin-bottom:12px;"
                    ></div>

                    <button
                        type="submit"
                        class="btn btn-primary"
                        id="reviewer-access-submit"
                    >
                        Activate Reviewer Access
                    </button>
                </form>
            </div>
        </div>
    `;

    const form = container.querySelector("#reviewer-access-form");
    const codeInput = container.querySelector("#reviewer-access-code");
    const feedback = container.querySelector("#reviewer-access-feedback");
    const submitButton = container.querySelector("#reviewer-access-submit");

    form.addEventListener("submit", async (event) => {
        event.preventDefault();

        const code = codeInput.value.trim();

        if (!code) {
            feedback.textContent = "Please enter the access code.";
            return;
        }

        submitButton.disabled = true;
        feedback.textContent = "Checking access code...";

        try {
            const updatedUser = await requestJson(
                "/api/auth/reviewer-access",
                {
                    method: "POST",
                    body: JSON.stringify({ code }),
                }
            );

            if (updatedUser.role !== "REVIEWER") {
                throw new Error("Reviewer activation was not completed.");
            }

            feedback.textContent = "Reviewer access activated.";

            // Update the application and open the existing review queue.
            await onActivated(updatedUser);

        } catch (error) {
            feedback.textContent = activationErrorMessage(error);
            submitButton.disabled = false;
        }
    });
}


// ==========================================
// REVIEWER ACCESS PAGE
// ==========================================

export async function renderReviewerAccess(container, onActivated) {
    container.innerHTML = `
        <div class="state-box">
            <div class="spinner"></div>
            <div>Checking account permissions...</div>
        </div>
    `;

    try {
        const user = await requestJson("/api/auth/me");

        if (
            user.role === "REVIEWER" ||
            user.role === "ADMIN"
        ) {
            await onActivated(user);
            return;
        }

        if (user.role !== "USER") {
            container.innerHTML = `
                <div class="banner banner-error">
                    Your account does not have permission to access this page.
                </div>
            `;
            return;
        }

        renderActivationForm(container, onActivated);

    } catch (error) {
        if (error.status === 401) {
            renderSignInRequired(container);
            return;
        }

        container.innerHTML = `
            <div class="banner banner-error">
                ${activationErrorMessage(error)}
            </div>
        `;
    }
}