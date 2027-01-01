
# MeasureHub

## Equipment Specifications and Measurement Management

MeasureHub is a web-based application for organising, storing and managing technical specifications and dimensional data for physical equipment, machinery and mechanical components.

It provides a searchable equipment catalogue, structured measurement records, equipment photographs and a controlled process for submitting and reviewing changes. Approved equipment records retain their technical information and version history, while users can generate PDF specification reports directly from the equipment detail page.

**Technology Stack:** Rust · Axum · Tokio · PostgreSQL · SQLx · JavaScript · HTML · CSS

---

## 1. Overview

MeasureHub provides a centralised platform for managing technical information associated with physical equipment and machinery.

Equipment specifications are maintained as structured records containing identification details, measurement attributes, units, tolerances, descriptions and photographs.

The application includes:

- A searchable equipment catalogue.
- Detailed equipment specification pages.
- Standardised measurement attributes and units.
- New equipment submissions and proposed amendments.
- A reviewer-controlled approval process.
- Equipment photographs and image management.
- Approved record version history.
- User authentication and role-based permissions.
- An application activity log.
- PDF specification reports.

The backend exposes a REST API, keeping application data management independent of the browser interface.

The catalogue can accommodate different equipment categories, including industrial machinery, agricultural machinery, mechanical assemblies, lifting equipment and other physical assets.

## 2. Equipment Catalogue

The catalogue provides access to approved equipment records.

Users can:

- Browse equipment records.
- Search by equipment name or model number.
- Search and filter by manufacturer.
- Filter by equipment category.
- Navigate through paginated results.
- Open individual equipment records to view their specifications.

Each catalogue entry includes equipment identification details, manufacturer, category, publication status and current record version.

### Equipment Details

The equipment detail page provides the available technical information for an individual record:

- Equipment name and model number.
- Manufacturer and category.
- Technical description.
- Measurement attributes and values.
- Measurement units.
- Positive and negative tolerances.
- Measurement notes.
- Equipment photographs.
- Current record version.
- Available version history.

Users can also initiate an edit request from an existing equipment record.

## 3. Structured Measurement Data

MeasureHub stores technical specifications as structured measurement records rather than relying entirely on unstructured text.

Examples of supported measurement attributes include:

- Overall length.
- Overall width.
- Overall height.
- Working width.
- Working depth.
- Outer diameter.
- Inner diameter.
- Stroke length.
- Thickness.
- Weight.
- Capacity.
- Operating pressure.

Each measurement is associated with a defined quantity type and unit.

| Quantity type | Example units |
|---|---|
| Length | mm, cm, m, in |
| Mass | kg, g, tonne |
| Volume | L, mL, m³ |
| Pressure | bar, kPa, Pa, MPa |

Individual measurements can store a numeric value, positive tolerance, negative tolerance and optional notes.

Decimal numeric values are used for stored measurements to avoid relying on floating-point representations for technical specifications.

## 4. Submissions and Review Workflow

MeasureHub separates proposed information from approved catalogue records.

Registered users can contribute new equipment information or propose changes to existing records without directly overwriting published specifications.

### New Equipment Submission

The submission process follows these steps:

1. The user opens the new submission page.
2. Equipment identification information is entered.
3. A manufacturer and equipment category are selected.
4. The technical description and measurements are provided.
5. Equipment photographs can be attached.
6. The backend validates the submitted information.
7. The proposal is stored as a pending submission.
8. An authorised reviewer examines the submission and records a decision.

New equipment is not added to the approved catalogue until it has been accepted through the review process.

### Equipment Edit Requests

Users can propose modifications to existing approved equipment records.

The application loads the current equipment information into a pre-populated form. The user modifies the relevant fields, provides a reason for the proposed change and submits the request.

The proposed information is stored separately from the published record until a reviewer approves it.

Edit requests include the expected version of the equipment record. This allows the application to identify situations where the approved record has changed since the request was created.

### Reviewer Workflow

Reviewers have access to a dedicated queue containing pending equipment submissions and edit requests.

A reviewer can:

- Examine submitted equipment information.
- Compare proposed changes with existing approved records.
- Inspect photographs attached to submissions.
- Approve submissions.
- Reject submissions with comments.
- Request corrections or additional information.

When changes are requested, the submitter can revise the proposal and return it for review.

### Approval and Publication

When a new equipment submission is approved:

- A new equipment record is created.
- Its measurement records are inserted into the approved database.
- Its initial approved version is recorded as version 1.
- Approved submission photographs are added to the equipment image collection.

When an edit request is approved:

- The existing equipment record is updated.
- Its version number is incremented.
- The approved measurements and metadata are saved.
- A new version snapshot is recorded.

Related approval operations use database transactions so that equipment changes and their associated history records are committed together.

## 5. Record Status Management

MeasureHub maintains separate status fields for submissions and published equipment records.

### Submission Statuses

| Status | Description |
|---|---|
| `PENDING` | Awaiting reviewer action |
| `IN_REVIEW` | Currently under review |
| `NEEDS_CHANGES` | Further information or corrections have been requested |
| `APPROVED` | Accepted and published |
| `REJECTED` | Declined by a reviewer |
| `CANCELLED` | Submission cancellation state |

A revised submission that addresses reviewer feedback returns to the pending review workflow.

### Equipment Statuses

| Status | Description |
|---|---|
| `ACTIVE` | Published equipment record available in the active catalogue |
| `ARCHIVED` | Equipment record retained but no longer active |

Archived equipment records remain in the database rather than being permanently removed.

## 6. Equipment Photographs

Photographs provide visual reference information for equipment records.

MeasureHub supports images during both the submission process and the management of approved equipment.

### Submission Photographs

Users can attach photographs when submitting new equipment or revising an existing proposal.

These photographs are stored separately while the submission is awaiting review. They are not immediately treated as published equipment images.

### Approved Equipment Photographs

When a submission is approved, its photographs can be transferred into the approved equipment image collection.

Authorised reviewers and administrators can also manage photographs associated with existing equipment records.

Image management includes:

- Uploading photographs.
- Setting a primary photograph.
- Reordering photographs.
- Deleting photographs.
- Retaining uploaded filenames.
- Recording MIME type and file size.
- Storing optional alternative text.

Supported formats are JPEG, PNG and WebP.

For submission photographs, the application supports up to five images per submission revision, with a maximum of 10 MB per image and a combined limit of 50 MB.

### Image Storage

Image files are stored on the application filesystem. PostgreSQL maintains the associated metadata and storage references.

Two separate directories are used:

| Directory | Purpose |
|---|---|
| `uploads/` | Approved equipment photographs |
| `submission_uploads/` | Photographs associated with pending submissions |

This separation keeps proposed photographs distinct from images belonging to approved equipment records.

## 7. Equipment Version History

MeasureHub retains snapshots of approved equipment records as their specifications change.

The `equipment_versions` table stores:

- Equipment identifier.
- Version number.
- Snapshot of approved equipment data.
- User associated with the change, where available.
- Related submission reference, where available.
- Reason for the change.
- Creation timestamp.

The first approved equipment record begins at version 1.

Each subsequently approved amendment creates another version. Earlier snapshots remain available through the equipment version history endpoint and the equipment detail interface.

This makes it possible to inspect previous specifications without losing earlier approved values.

## 8. Audit Trail

MeasureHub includes an audit event system for recording important application activities.

The `audit_events` table stores:

- User associated with the action.
- Action name.
- Entity type.
- Entity identifier.
- Additional event details in JSON format.
- Timestamp.

Events are associated with relevant operations, including submission activity, photograph handling, review decisions and equipment archiving.

An administrator-only interface and API endpoint provide access to recorded events.

## 9. Authentication and User Roles

MeasureHub includes account registration, login and logout functionality.

Passwords are hashed using Argon2 before being stored in the database.

Authentication uses database-backed sessions with randomly generated session tokens. The application stores a hash of the session token in PostgreSQL rather than storing the original token.

Sessions are delivered through HTTP-only cookies and have a seven-day expiry period.

### User Roles

| Role | Main permissions |
|---|---|
| `USER` | Browse equipment, submit new records and request edits |
| `REVIEWER` | Review submissions, approve or reject proposals, manage equipment photographs and archive equipment |
| `ADMIN` | Reviewer permissions plus access to administrative audit records |

Newly registered accounts receive the `USER` role.

### Reviewer Demonstration Access

A demonstration mechanism allows users running their own local copy of MeasureHub to explore the reviewer workflow.

After registering and logging in, a user can activate reviewer permissions using the shared demonstration code:

`MEASUREHUB-REVIEWER-DEMO-2026`

This feature is intended for demonstration and local testing. It grants reviewer permissions only and does not provide administrator access.

It is a demonstration mechanism rather than a production account-provisioning method.

Additional authentication measures include request rate limiting, origin checks for state-changing browser requests and standard HTTP security headers.

## 10. PDF Equipment Specification Reports

Each equipment detail page includes an **Export PDF** function.

Users can generate a printable specification report containing the information available for the selected equipment record.

The report can include:

- MeasureHub report heading.
- Generation date and time.
- Equipment identification information.
- Manufacturer and equipment category.
- Technical description.
- Record identifier and current version.
- Equipment status.
- Measurement values and units.
- Positive and negative tolerances.
- Measurement notes.
- Available equipment photographs.

### PDF Generation

PDF reporting uses the browser's print functionality together with dedicated print-specific CSS styles.

When the user selects **Export PDF**, the application prepares a print-friendly version of the equipment details and opens the browser's print dialog.

The user can then select **Save as PDF**.

This is a client-side reporting feature. The application does not generate a server-side PDF file.

## 11. System Architecture

MeasureHub uses a single application architecture in which the Rust backend serves both the REST API and the frontend files.

The browser communicates with the backend through same-origin HTTP requests. API responses use JSON, while photograph uploads use multipart form data.

### Architecture Overview

```text
                    USER BROWSER
                         |
                         |
                HTML / CSS / JavaScript
                         |
                         |
                Same-Origin HTTP Requests
                         |
                         |
                    AXUM BACKEND
                         |
                +--------+--------+
                |                 |
                |                 |
             REST API         Static Files
                |              frontend/
                |
             SQLx Queries
                |
                |
             POSTGRESQL
                |
          +-----+------+
          |            |
     Equipment Data  Workflow Data
          |            |
     Measurements   Submissions
     Manufacturers  Revisions
     Units          Reviews
     Attributes     Version History
                    Audit Events

                FILE STORAGE
                     |
             +-------+-------+
             |               |
          uploads/     submission_uploads/
          Approved        Pending
          Photographs     Photographs
```

### Backend Technologies

| Technology | Purpose |
|---|---|
| Rust | Backend programming language |
| Axum | HTTP routing and request handling |
| Tokio | Asynchronous runtime |
| SQLx | PostgreSQL communication |
| Serde / Serde JSON | Request and response serialization |
| `rust_decimal` | Decimal measurement values |
| Argon2 | Password hashing |
| SHA-256 | Session token hashing |
| Rust `image` crate | Image validation and processing |
| Utoipa and Swagger UI | API documentation |

### Frontend Technologies

The browser interface uses:

- HTML5.
- CSS3.
- Vanilla JavaScript.
- JavaScript ES modules.
- Fetch API.
- FormData for image uploads.
- Browser print functionality for PDF reporting.

The frontend does not require a separate Node.js build process.

Axum serves the `frontend/` directory directly, while API requests are handled by the same application.

### Database

PostgreSQL is used as the primary relational database.

SQLx executes parameterised queries and manages database transactions.

The database contains separate tables for approved equipment, measurement definitions, user accounts, submission requests, review decisions, approved version snapshots, image metadata and audit events.

## 12. Database Structure

The database is established through six numbered SQL migration files, applied in ascending numerical order.

| Migration | Main purpose |
|---|---|
| `001_create_core_tables.sql` | Core tables, roles, users, manufacturers and equipment types |
| `002_create_equipment_measurements.sql` | Units, measurement attributes, equipment, measurements and approved equipment images |
| `003_create_review_workflow_and_history.sql` | Submission workflow, revisions, review decisions, version history and audit events |
| `004_create_auth_sessions.sql` | Authentication sessions |
| `005_add_approved_equipment_link.sql` | Relationship between approved submissions and resulting equipment records |
| `006_submission_images.sql` | Photographs attached to submission revisions |

### Main Database Tables

| Table | Purpose |
|---|---|
| `roles` | Defines application roles |
| `users` | Stores registered users and password hashes |
| `auth_sessions` | Stores hashed session tokens and expiry information |
| `manufacturers` | Stores equipment manufacturer information |
| `equipment_types` | Stores equipment categories |
| `units` | Defines supported physical units |
| `measurement_attributes` | Defines standardised measurement parameters |
| `equipment` | Stores approved equipment records |
| `equipment_measurements` | Stores approved equipment measurements |
| `equipment_images` | Stores approved equipment image metadata |
| `equipment_submissions` | Stores new equipment submissions and edit requests |
| `equipment_submission_revisions` | Stores proposed data revisions |
| `submission_reviews` | Stores reviewer decisions and comments |
| `equipment_versions` | Stores approved equipment snapshots |
| `submission_images` | Stores photographs attached to submission revisions |
| `audit_events` | Stores application activity events |

## 13. Embedded-System Integration

MeasureHub provides a REST API that can support integration with applications beyond the browser interface.

An embedded application developed using Qt 6 and C++17 on embedded Linux could communicate with the MeasureHub API over HTTP, retrieve equipment specifications and measurement data in JSON format, and display the information through a native embedded user interface.

This approach allows the same equipment database to serve browser-based users and potential embedded applications.

The current application provides the REST API and browser-based interface. A Qt 6/C++17 embedded client has not been developed.

## 14. REST API

The API uses Axum to handle HTTP requests and return JSON responses for application data.

### System Endpoints

| Method | Endpoint | Purpose |
|---|---|---|
| GET | `/health` | Application health check |
| GET | `/db-health` | Database health check |

### Reference Data

| Method | Endpoint | Purpose |
|---|---|---|
| GET | `/api/equipment-types` | List equipment categories |
| GET | `/api/manufacturers` | List manufacturers |
| GET | `/api/measurement-attributes` | List measurement attributes |

### Equipment Catalogue

| Method | Endpoint | Purpose |
|---|---|---|
| GET | `/api/equipment` | Search and paginate equipment records |
| GET | `/api/equipment/{id}` | Retrieve an equipment record |
| POST | `/api/equipment/{id}/archive` | Archive an active equipment record |

The catalogue endpoint supports search, manufacturer filtering, category filtering and pagination through query parameters.

### Authentication

| Method | Endpoint | Purpose |
|---|---|---|
| POST | `/api/auth/register` | Register a new user |
| POST | `/api/auth/login` | Authenticate a user |
| GET | `/api/auth/me` | Retrieve the current authenticated user |
| POST | `/api/auth/logout` | End the current session |
| POST | `/api/auth/reviewer-access` | Activate reviewer access using the demonstration code |

### Submissions and Edit Requests

| Method | Endpoint | Purpose |
|---|---|---|
| POST | `/api/submissions` | Create a new equipment submission |
| POST | `/api/submissions/with-images` | Create a submission with photographs |
| GET | `/api/submissions/mine` | List the current user's submissions |
| POST | `/api/submissions/{id}/revisions` | Submit a revised proposal |
| POST | `/api/submissions/{id}/revisions/with-images` | Submit a revision with photographs |
| POST | `/api/equipment/{id}/edit-requests` | Request changes to approved equipment |
| POST | `/api/equipment/{id}/edit-requests/with-images` | Request changes with photographs |

### Review Operations

| Method | Endpoint | Purpose |
|---|---|---|
| GET | `/api/review/submissions` | Retrieve the reviewer queue |
| POST | `/api/review/submissions/{id}/decision` | Approve, reject or request changes |
| GET | `/api/review/submissions/{id}/images` | List submission photographs |
| GET | `/api/review/submissions/{submission_id}/images/{image_id}/file` | Retrieve a submitted photograph |

### Version History

| Method | Endpoint | Purpose |
|---|---|---|
| GET | `/api/equipment/{id}/versions` | Retrieve approved equipment version history |

### Equipment Photographs

| Method | Endpoint | Purpose |
|---|---|---|
| GET | `/api/equipment/{id}/images` | List equipment photographs |
| POST | `/api/equipment/{id}/images` | Upload an equipment photograph |
| PUT | `/api/equipment/{equipment_id}/images/{image_id}/primary` | Set the primary photograph |
| DELETE | `/api/equipment/{equipment_id}/images/{image_id}` | Delete an equipment photograph |
| PUT | `/api/equipment/{id}/images/reorder` | Change photograph display order |

### Audit Events

| Method | Endpoint | Purpose |
|---|---|---|
| GET | `/api/admin/audit-events` | Retrieve administrator audit events |

### API Documentation

Swagger UI is available when the application is running:

`http://127.0.0.1:3000/swagger-ui`

The OpenAPI document describes the documented application routes. Additional workflow and image operations are also registered in the application router.

## 15. Input Validation

The backend validates incoming equipment information before accepting it.

Examples include:

- Equipment name is required and limited to 200 characters.
- Model number is required and limited to 100 characters.
- Manufacturer and equipment category must refer to valid database records.
- At least one measurement must be provided.
- A submission can contain up to 100 measurements.
- Measurement attributes must be active and valid.
- Duplicate measurement attributes are not accepted within one submission.
- Measurement values and tolerances cannot be negative.
- Measurement notes are limited to 1,000 characters.
- Technical descriptions are limited to 5,000 characters.
- Edit requests must include a reason and the expected equipment version.

Database constraints provide additional validation for relationships, uniqueness, measurement values and status fields.

## 16. Workflow Verification

The repository includes PowerShell scripts for checking important application workflows.

### Authorization Verification

File: `scripts/test-authorization.ps1`

This script checks permission boundaries, including:

- Unauthenticated users cannot submit equipment.
- Users can register and authenticate.
- Normal users cannot access reviewer-only operations.
- Backend permission checks are enforced for protected routes.

### Workflow Verification

File: `scripts/test-workflow.ps1`

This script exercises the equipment submission and review lifecycle, including:

- Application and database health checks.
- Retrieving reference data.
- Registering and authenticating a user.
- Creating an equipment submission.
- Reviewer activation and review operations.
- Requesting changes and submitting revisions.
- Approving new equipment.
- Confirming publication in the catalogue.
- Checking approved version history.
- Creating and approving an edit request.

The workflow script accepts an optional reviewer email and can prompt for reviewer credentials when required.

Run these scripts from PowerShell after starting the backend and preparing the database.

## 17. Local Installation and Setup

### Prerequisites

Install the following:

- Rust toolchain and Cargo.
- PostgreSQL.
- Git.
- A modern web browser.
- PowerShell on Windows, if using the included verification scripts.

### Step 1: Clone the Repository

```powershell
git clone https://github.com/thqzim/measurehub.git
cd measurehub
```

### Step 2: Create the Database

Create a PostgreSQL database named:

```sql
CREATE DATABASE measurehub;
```

### Step 3: Apply Database Migrations

Execute the six numbered SQL migration files in the `migrations/` directory in ascending numerical order.

This can be done using pgAdmin's Query Tool or the PostgreSQL command-line client.

Example:

```powershell
psql -U postgres -d measurehub -f "migrations/<migration-file>.sql"
```

Repeat for each migration while maintaining the numerical order.

Migrations are applied manually before starting the application.

### Step 4: Configure Environment Variables

Create a local `.env` file in the project root. The repository includes `.env.example` as a configuration template.

Example:

```env
DATABASE_URL=postgres://postgres:YOUR_PASSWORD@localhost:5432/measurehub
APP_ENV=development
APP_ORIGIN=http://127.0.0.1:3000
COOKIE_SECURE=false
```

Replace `YOUR_PASSWORD` with the password configured for your PostgreSQL account.

The `.env` file contains local configuration and should not be committed to version control.

### Step 5: Start the Application

From the project root, run:

```powershell
cargo run
```

Cargo compiles the application and starts the Rust backend.

### Step 6: Open MeasureHub

Open the application in a browser:

`http://127.0.0.1:3000`

Useful endpoints:

| Address | Purpose |
|---|---|
| `http://127.0.0.1:3000` | MeasureHub application |
| `http://127.0.0.1:3000/health` | Application health check |
| `http://127.0.0.1:3000/db-health` | Database health check |
| `http://127.0.0.1:3000/swagger-ui` | API documentation |

## 18. Project Structure

The main repository structure is:

```text
measurehub/
│
├── frontend/
│   ├── css/
│   │   └── styles.css
│   │
│   ├── js/
│   │   ├── api.js
│   │   ├── app.js
│   │   ├── audit.js
│   │   ├── catalogue.js
│   │   ├── dashboard.js
│   │   ├── edit-request.js
│   │   ├── equipment-details.js
│   │   ├── my-submissions.js
│   │   ├── review.js
│   │   ├── reviewer-access.js
│   │   ├── reviewer.js
│   │   └── submission.js
│   │
│   └── index.html
│
├── migrations/
│   ├── 001_create_core_tables.sql
│   ├── 002_create_equipment_measurements.sql
│   ├── 003_create_review_workflow_and_history.sql
│   ├── 004_create_auth_sessions.sql
│   ├── 005_add_approved_equipment_link.sql
│   └── 006_submission_images.sql
│
├── scripts/
│   ├── test-authorization.ps1
│   └── test-workflow.ps1
│
├── src/
│   ├── archive.rs
│   ├── audit.rs
│   ├── auth.rs
│   ├── images.rs
│   ├── main.rs
│   ├── openapi.rs
│   ├── reviewer.rs
│   ├── submission_images.rs
│   ├── submissions.rs
│   └── versions.rs
│
├── uploads/
├── submission_uploads/
│
├── Cargo.toml
├── Cargo.lock
├── .env.example
├── .gitignore
├── LICENSE
└── README.md
```

The `target/` directory is generated by Cargo during compilation and is not part of the source code.

The `uploads/` and `submission_uploads/` directories contain runtime image files. These are excluded from Git and managed as application data.

Each developer creates their own local `.env` file using `.env.example` as a template.

## 19. Potential Enhancements

Possible areas for further development include:

- User-selectable catalogue sorting.
- Additional measurement attributes and unit definitions.
- More advanced catalogue filtering.
- Additional reporting formats.
- Cloud-based object storage for equipment photographs.
- Automated database migration management.
- Integration with native embedded applications.

MeasureHub currently focuses on physical equipment specifications. It does not collect live sensor readings or real-time machine operating data.

## 20. Project Summary

MeasureHub combines a structured equipment database with a browser-based interface and a Rust REST API.

The application brings together relational database design, asynchronous backend development, authentication, role-based permissions, file handling, submission workflows, reviewer decisions and version tracking.

It also provides printable PDF specification reports for individual equipment records.

The result is a flexible equipment information management application built around consistent technical records, controlled publication and traceable changes.

---

## License

This project is licensed under the MIT License. See the `LICENSE` file for details.

