# MeasureHub

## Web-Based Measurements Database for Agricultural Implements and Industrial Equipment

MeasureHub is a browser-based measurements database designed to store, browse and manage structured technical specifications for physical equipment, agricultural implements and industrial components.

The application provides a central catalogue of approved equipment records, with standardized measurement attributes, units, tolerances, technical descriptions and photographs. Users can propose new equipment records or request changes to existing records. These proposals are handled through a review workflow so that unapproved information does not directly modify the published catalogue.

The project was developed using Rust, Axum, PostgreSQL and a modular HTML, CSS and JavaScript frontend.

---

## 1. Project Objectives

The main objective of MeasureHub is to provide a structured and controlled system for managing equipment measurement data.

The application was designed to:

- Provide a browser-based interface for browsing approved equipment records.
- Store equipment specifications using standardized measurement attributes and units.
- Allow authenticated users to submit new equipment records.
- Allow users to propose changes to existing approved records without modifying them directly.
- Route new submissions and edit requests through a reviewer approval process.
- Preserve previous approved versions when equipment specifications change.
- Allow photographs to be attached to new submissions and approved equipment records.
- Maintain a record of important submission, review and equipment-related activities.
- Generate PDF specification reports for individual equipment records.

## 2. Main Features

### Equipment Catalogue

The catalogue provides access to approved equipment records.

Users can:

- Browse equipment records.
- Search by equipment name, model number or manufacturer.
- Filter by manufacturer.
- Filter by equipment category.
- Navigate through paginated results.
- Open individual equipment records to view their technical specifications.

Each equipment record includes its name, model number, manufacturer, category, technical description, publication status and current version.

### Equipment Details

The equipment detail page displays the complete available information for an approved record, including:

- Equipment identification.
- Manufacturer and equipment category.
- Technical description.
- Measurement attributes and their recorded values.
- Measurement units.
- Positive and negative tolerances.
- Measurement notes.
- Equipment photographs.
- Current record version.
- Available version history.

Users can also initiate an edit request from an existing equipment record.

### Structured Measurement Data

MeasureHub uses predefined measurement attributes rather than storing technical specifications as unstructured text.

Examples of supported attributes include:

- Overall length
- Overall width
- Overall height
- Working width
- Working depth
- Outer diameter
- Inner diameter
- Stroke length
- Thickness
- Weight
- Capacity
- Operating pressure

Each measurement is associated with a defined quantity type and canonical unit.

Supported quantity types include:

| Quantity type | Example units |
|---|---|
| Length | mm, cm, m, in |
| Mass | kg, g, tonne |
| Volume | L, mL, m³ |
| Pressure | bar, kPa, Pa, MPa |

Each equipment measurement can store a numeric value, positive tolerance, negative tolerance and optional notes.

The database uses numeric decimal values for measurement data to avoid relying on floating-point representations for stored specifications.

---

## 3. Submission and Review Workflow

A central design principle of MeasureHub is the separation of proposed data from approved catalogue data.

Users cannot directly overwrite published equipment specifications. Instead, they submit proposals that must be reviewed before publication.

### New Equipment Submission

1. The user opens the New Submission page.
2. The user enters equipment identification details.
3. The user selects a manufacturer and equipment category.
4. The user enters the technical description and measurements.
5. The user can attach equipment photographs.
6. The application validates the submitted information.
7. The submission is stored as a pending request.
8. A reviewer examines the proposal and makes a decision.

A new submission is not added to the approved equipment catalogue until it has been approved.

### Edit Request

1. The user opens an existing approved equipment record.
2. The user selects the edit request option.
3. The application loads the current equipment information into a pre-populated form.
4. The user modifies the relevant fields and measurements.
5. The user provides a reason for the proposed change.
6. The proposed changes are stored separately from the published record.
7. A reviewer examines the request and makes a decision.

The edit request includes the expected version of the equipment record. This allows the application to detect cases where the approved record has changed since the edit request was created.

### Reviewer Workflow

Reviewers have access to a dedicated moderation queue containing pending new equipment submissions and edit requests.

A reviewer can:

- Examine the submitted equipment information.
- Compare proposed changes with the existing approved record.
- Inspect photographs attached to submissions.
- Approve a submission.
- Reject a submission with comments.
- Request changes or clarification with reviewer comments.

New submissions and edit requests require reviewer action before they can affect the published catalogue.

When a reviewer requests changes, the submitter can revise the proposal. The revised proposal receives a new revision number and returns to the pending review workflow.

### Approval and Publication

When a new equipment submission is approved:

- A new equipment record is created.
- Its measurement records are inserted into the approved database.
- Its initial approved version is recorded as version 1.
- Approved submission photographs are promoted to the equipment image collection.

When an edit request is approved:

- The existing equipment record is updated.
- Its current version number is incremented.
- The new approved measurements and metadata are saved.
- A new version snapshot is recorded.

Database transactions are used to group related approval operations so that the approved equipment changes and associated history records are committed together.

---

## 4. Status Management

MeasureHub uses separate status fields for submissions and published equipment records.

### Submission statuses

| Status | Meaning |
|---|---|
| `PENDING` | Awaiting reviewer action |
| `IN_REVIEW` | Under review |
| `NEEDS_CHANGES` | Reviewer has requested changes or clarification |
| `APPROVED` | Accepted and published |
| `REJECTED` | Declined by a reviewer |
| `CANCELLED` | Submission cancellation state supported by the database schema |

A revised submission that has addressed reviewer feedback returns to `PENDING`.

### Equipment statuses

| Status | Meaning |
|---|---|
| `ACTIVE` | Published equipment record available in the active catalogue |
| `ARCHIVED` | Equipment record no longer active but retained in the database |

Archived equipment records are not treated as active catalogue records.

The implementation uses these database status values rather than the original proposed labels such as `DRAFT`, `PENDING REVIEW` and `NEEDS CLARIFICATION`.

---

## 5. Equipment Photographs

Photographs are an important part of the equipment record.

MeasureHub supports photographs at two stages:

**Submission photographs**

Users can attach photographs when submitting new equipment or revising a proposal. These images are stored separately while the submission is awaiting review. They are not immediately published as equipment photographs.

**Approved equipment photographs**

Once a submission is approved, its photographs can be promoted to the approved equipment image collection.

Authorized reviewers and administrators can also manage photographs on existing equipment records.

Image management includes:

- Uploading photographs.
- Setting a primary photograph.
- Reordering photographs.
- Deleting photographs.
- Storing original filenames and optional alternative text.
- Recording MIME type, file size and upload metadata.

Supported formats are JPEG, PNG and WebP.

For submission photographs, the application allows up to five images, with a maximum of 10 MB per image and a combined limit of 50 MB.

### Image Storage

Image files are stored on the application filesystem. Their metadata and storage references are maintained in PostgreSQL.

The application uses separate directories:

- `submission_uploads/` for photographs associated with pending submissions.
- `uploads/` for approved equipment photographs.

This separation helps prevent unapproved submission photographs from being treated as published equipment images.

---

## 6. Version History

MeasureHub maintains approved version snapshots for equipment records.

The `equipment_versions` table stores:

- Equipment ID.
- Version number.
- JSON snapshot of the approved equipment data.
- User responsible for the change, where available.
- Source submission reference, where available.
- Change reason.
- Creation timestamp.

The initial approved equipment record starts at version 1.

Each subsequently approved edit creates another version. Previous snapshots remain available through the equipment version history endpoint and the equipment detail interface.

This allows users to inspect how an approved equipment specification has changed over time without losing the earlier approved values.

---

## 7. Audit Trail

The application includes an audit event system for recording important actions.

The `audit_events` table stores:

- Acting user.
- Action name.
- Entity type.
- Entity ID.
- Additional event details in JSON format.
- Timestamp.

Events are associated with relevant application operations, including submission activity, photograph handling, review decisions and equipment archiving.

An administrator-only audit log interface and API endpoint provide access to recorded events.

---

## 8. Authentication and User Roles

MeasureHub includes account registration, login and logout functionality.

Passwords are hashed using Argon2 before they are stored in the database.

Authentication uses database-backed sessions with randomly generated session tokens. The application stores a hash of the session token in PostgreSQL rather than storing the original token.

Sessions are delivered through an HTTP-only cookie and have a seven-day expiry period.

### User roles

| Role | Main permissions |
|---|---|
| `USER` | Browse equipment, submit new records and request edits |
| `REVIEWER` | Review submissions, approve or reject proposals, manage equipment photographs and archive equipment |
| `ADMIN` | Reviewer permissions plus access to administrative audit records |

Newly registered users receive the `USER` role.

For demonstration purposes, an authenticated user can activate reviewer access using the public demonstration code displayed in the application documentation:

`MEASUREHUB-REVIEWER-DEMO-2026`

This grants reviewer permissions only. It does not grant administrator access and is intended for demonstration purposes rather than real-world account provisioning.

The application also includes authentication rate limiting, origin checks for state-changing browser requests and standard HTTP security headers.

---

## 9. PDF Specification Reports

The equipment detail page includes an Export PDF function.

The report is generated from the equipment information currently retrieved by the application.

The generated specification report includes:

- MeasureHub report heading.
- Generation date and time.
- Equipment identification information.
- Manufacturer and equipment category.
- Technical description.
- Record ID and current version.
- Equipment status.
- Measurement values and units.
- Positive and negative tolerances.
- Measurement notes.
- Available equipment photographs.

PDF generation uses the browser's print functionality and the application's print-specific CSS styles.

The user selects **Export PDF**, then uses the browser print dialog to save the report as a PDF file.

This is a client-side reporting feature. It does not generate a server-side PDF file.

---

## 10. System Architecture

MeasureHub uses a single application architecture in which the Rust backend serves both the REST API and the frontend files.

The browser communicates with the backend through same-origin HTTP requests. API responses use JSON, while photograph uploads use multipart form data.

### Architecture overview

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
              +-------+-------+
              |               |
              |               |
         REST API         Static Files
              |           frontend/
              |
         SQLx Queries
              |
              |
          POSTGRESQL
              |
       +------+------+
       |             |
  Equipment Data  Workflow Data
       |             |
       |             |
  Measurements   Submissions
  Manufacturers  Revisions
  Units           Reviews
  Attributes      Version History
                  Audit Events

              |
              |
        FILE STORAGE
              |
       +------+------+
       |             |
  uploads/      submission_uploads/
  Approved       Pending
  Photographs    Photographs
```

### Backend

The backend is written in Rust using:

- Axum for HTTP routing and request handling.
- Tokio for asynchronous execution.
- SQLx for PostgreSQL communication.
- Serde and Serde JSON for request and response serialization.
- `rust_decimal` for decimal measurement values.
- Argon2 for password hashing.
- SHA-256 for session token hashing.
- The Rust `image` crate for image validation and processing.
- Utoipa and Swagger UI for API documentation.

### Frontend

The frontend uses standard browser technologies:

- HTML5
- CSS3
- Vanilla JavaScript
- JavaScript ES modules
- Fetch API
- FormData for image uploads
- Browser print functionality for PDF reporting

The frontend does not require a separate Node.js build process.

Axum serves the `frontend/` directory directly, while API requests are handled by the same application.

### Database

PostgreSQL is used as the primary relational database.

SQLx executes parameterized database queries and manages database transactions.

The database contains separate tables for approved equipment, measurement definitions, user accounts, submission requests, review decisions, approved version snapshots, image metadata and audit events.

---

## 11. Database Structure

The database is created through six numbered SQL migration files.

The migrations are applied in numeric order.

| Migration | Main purpose |
|---|---|
| 001 | Core tables: roles, users, manufacturers and equipment types |
| 002 | Units, measurement attributes, equipment, measurements and approved equipment images |
| 003 | Submission workflow, revisions, review decisions, version history and audit events |
| 004 | Authentication sessions |
| 005 | Link between approved submissions and resulting equipment records |
| 006 | Photographs attached to submission revisions |

### Main database tables

| Table | Purpose |
|---|---|
| `roles` | Defines application roles |
| `users` | Stores registered users and password hashes |
| `auth_sessions` | Stores hashed session tokens and expiry information |
| `manufacturers` | Stores equipment manufacturers |
| `equipment_types` | Stores equipment categories |
| `units` | Defines supported physical units |
| `measurement_attributes` | Defines standardized measurement parameters |
| `equipment` | Stores approved equipment records |
| `equipment_measurements` | Stores approved equipment measurements |
| `equipment_images` | Stores approved equipment image metadata |
| `equipment_submissions` | Stores new equipment and edit requests |
| `equipment_submission_revisions` | Stores proposed data revisions |
| `submission_reviews` | Stores reviewer decisions and comments |
| `equipment_versions` | Stores immutable approved equipment snapshots |
| `submission_images` | Stores photographs attached to submission revisions |
| `audit_events` | Stores application activity events |

---

### Embedded-System Integration

MeasureHub provides a REST API that can support future integration
with embedded applications.

An embedded application developed using Qt 6 and C++17 on embedded
Linux could communicate with the MeasureHub API over HTTP, retrieve
equipment specifications and measurement data in JSON format, and
display the information through a native embedded user interface.

This approach allows the same central equipment database to serve
both browser-based users and future embedded applications.

**Current scope:** The Qt 6/C++17 embedded client has not been
implemented. The current project provides the REST API and
browser-based application.

## 12. REST API

The API is implemented using Axum and returns JSON responses for application data.

### System endpoints

| Method | Endpoint | Purpose |
|---|---|---|
| GET | `/health` | Application health check |
| GET | `/db-health` | Database health check |

### Reference data

| Method | Endpoint | Purpose |
|---|---|---|
| GET | `/api/equipment-types` | List equipment categories |
| GET | `/api/manufacturers` | List manufacturers |
| GET | `/api/measurement-attributes` | List measurement attributes |

### Equipment catalogue

| Method | Endpoint | Purpose |
|---|---|---|
| GET | `/api/equipment` | Search and paginate equipment records |
| GET | `/api/equipment/{id}` | Retrieve an equipment record |
| POST | `/api/equipment/{id}/archive` | Archive an active equipment record |

The catalogue endpoint supports search, manufacturer filtering, equipment category filtering and pagination through query parameters.

### Authentication

| Method | Endpoint | Purpose |
|---|---|---|
| POST | `/api/auth/register` | Register a new user |
| POST | `/api/auth/login` | Authenticate a user |
| GET | `/api/auth/me` | Retrieve the current authenticated user |
| POST | `/api/auth/logout` | End the current session |
| POST | `/api/auth/reviewer-access` | Activate reviewer access using the demonstration code |

### Submissions and edit requests

| Method | Endpoint | Purpose |
|---|---|---|
| POST | `/api/submissions` | Create a new equipment submission |
| POST | `/api/submissions/with-images` | Create a submission with photographs |
| GET | `/api/submissions/mine` | List the current user's submissions |
| POST | `/api/submissions/{id}/revisions` | Submit a revised proposal |
| POST | `/api/submissions/{id}/revisions/with-images` | Submit a revision with photographs |
| POST | `/api/equipment/{id}/edit-requests` | Request changes to approved equipment |
| POST | `/api/equipment/{id}/edit-requests/with-images` | Request changes with photographs |

### Review operations

| Method | Endpoint | Purpose |
|---|---|---|
| GET | `/api/review/submissions` | Retrieve the reviewer queue |
| POST | `/api/review/submissions/{id}/decision` | Approve, reject or request changes |
| GET | `/api/review/submissions/{id}/images` | List submission photographs |
| GET | `/api/review/submissions/{submission_id}/images/{image_id}/file` | Retrieve a submitted photograph |

### Version history

| Method | Endpoint | Purpose |
|---|---|---|
| GET | `/api/equipment/{id}/versions` | Retrieve approved equipment version history |

### Equipment photographs

| Method | Endpoint | Purpose |
|---|---|---|
| GET | `/api/equipment/{id}/images` | List equipment photographs |
| POST | `/api/equipment/{id}/images` | Upload an equipment photograph |
| PUT | `/api/equipment/{equipment_id}/images/{image_id}/primary` | Set the primary photograph |
| DELETE | `/api/equipment/{equipment_id}/images/{image_id}` | Delete an equipment photograph |
| PUT | `/api/equipment/{id}/images/reorder` | Change photograph display order |

### Audit events

| Method | Endpoint | Purpose |
|---|---|---|
| GET | `/api/admin/audit-events` | Retrieve administrator audit events |

The application also provides Swagger UI at:

`http://127.0.0.1:3000/swagger-ui`

The current OpenAPI document describes the core system, reference data and equipment catalogue endpoints. The complete application router includes additional workflow and image endpoints.

---

## 13. Input Validation

The backend performs validation before accepting proposed equipment data.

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

---

## 14. Testing

The project includes PowerShell scripts for testing important application workflows.

### Authorization tests

File: `scripts/test-authorization.ps1`

This script checks authorization boundaries, including:

- Unauthenticated users cannot submit equipment.
- Users can register and authenticate.
- Normal users cannot access reviewer-only operations.
- User permissions are enforced by the backend.

### Workflow integration tests

File: `scripts/test-workflow.ps1`

This script exercises the equipment submission and review lifecycle, including:

- Health and database checks.
- Retrieving reference data.
- Registering and authenticating a user.
- Creating a new equipment submission.
- Reviewer access and review operations.
- Requesting changes and submitting a new revision.
- Approving new equipment.
- Confirming publication in the equipment catalogue.
- Checking approved version history.
- Creating and approving an edit request.

The workflow script accepts an optional reviewer email and prompts for reviewer credentials when required.

Run these scripts from PowerShell after starting the backend and preparing the database.

---

## 15. Local Installation and Setup

### Prerequisites

Install the following:

- Rust toolchain and Cargo.
- PostgreSQL.
- Git.
- A browser.
- PowerShell on Windows, if using the included test scripts.

### Step 1: Clone the repository

```powershell
git clone https://github.com/thqzim/measurehub.git
cd measurehub
```

### Step 2: Create the database

Create a PostgreSQL database named:

```sql
CREATE DATABASE measurehub;
```

### Step 3: Apply database migrations

Run the six numbered SQL migration files in the `migrations/` directory in ascending numerical order.

This can be done using pgAdmin's Query Tool or the PostgreSQL command-line client.

Example:

```powershell
psql -U postgres -d measurehub -f "migrations/<migration-file>.sql"
```

Repeat for each migration, preserving the numeric order.

The migrations are applied manually. The application does not automatically execute them when it starts.

### Step 4: Configure environment variables

Create a `.env` file in the project root.

Example:

```env
DATABASE_URL=postgres://postgres:YOUR_PASSWORD@localhost:5432/measurehub
APP_ENV=development
APP_ORIGIN=http://127.0.0.1:3000
COOKIE_SECURE=false
```

Replace `YOUR_PASSWORD` with the password configured for your PostgreSQL user.

Do not commit the `.env` file to version control.

### Step 5: Start the application

From the project root:

```powershell
cargo run
```

Cargo compiles the application and starts the Rust backend.

### Step 6: Open MeasureHub

Open the application in a browser:

```text
http://127.0.0.1:3000
```

Useful endpoints:

```text
Application:    http://127.0.0.1:3000
Health check:   http://127.0.0.1:3000/health
Database check: http://127.0.0.1:3000/db-health
Swagger UI:     http://127.0.0.1:3000/swagger-ui
```

---

## 16. Project Structure

The main project structure is:

```text
measurehub-api/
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
│   ├── 001 - Core Tables
│   ├── 002 - Equipment and Measurements
│   ├── 003 - Review Workflow and History
│   ├── 004 - Authentication Sessions
│   ├── 005 - Approved Equipment Link
│   └── 006 - Submission Images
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
│   └── equipment/
│
├── submission_uploads/
│
├── Cargo.toml
├── Cargo.lock
├── .env
├── .gitignore
└── README.md
```

The `target/` directory is generated by Cargo during compilation and is not part of the source code.

The `uploads/` and `submission_uploads/` directories contain runtime image files. They are excluded from Git and should be managed as application data.

---

## 17. Current Scope and Known Limitations

The implemented application covers the main browsing, submission, review, versioning, photograph and reporting workflows.

There are a few differences between the original project requirements and the delivered implementation that are important to document accurately.

**SQL export**

The original brief specified a downloadable SQL export containing the complete database schema, constraints, indexes, lookup data and approved equipment records as portable SQL statements.

This feature was not implemented.

The delivered application provides PDF specification reports instead. A PDF report is intended for reading and sharing individual equipment specifications. It is not a substitute for a database backup, SQL export or portable database migration.

**Catalogue sorting**

The catalogue currently supports searching, manufacturer and category filtering, and pagination. User-selectable sorting is not implemented in the current frontend.

**Measurement data scope**

MeasureHub stores physical equipment specifications. It does not collect live sensor readings or real-time machine operating data.

**Status terminology**

The implementation uses the database statuses documented in Section 4 rather than every proposed status label in the original assignment.

**Deployment configuration**

The current server startup code binds to `127.0.0.1:3000`. A cloud deployment will require the server bind address and port to be made configurable for the hosting environment.

---

## 18. Storage and Deployment Considerations

The application uses PostgreSQL for structured data and local filesystem storage for image files.

A deployment must preserve both:

1. The PostgreSQL database.
2. The `uploads/` and `submission_uploads/` directories.

A database backup alone will not preserve the photograph files.

The hosting environment must provide persistent storage for these directories. The production environment must also use the correct public application origin and HTTPS cookie settings.

For production configuration:

- Set `APP_ENV=production`.
- Set `APP_ORIGIN` to the exact public HTTPS origin.
- Set `COOKIE_SECURE=true`.
- Keep database credentials outside the source repository.
- Ensure image storage survives application restarts and redeployments.

The server's current local-only binding must also be changed before deploying it to a hosting platform.

---

## 19. Future Improvements

Potential extensions include:

- Portable SQL export and import for the complete approved dataset.
- User-selectable catalogue sorting.
- Additional measurement attributes and unit definitions.
- More advanced catalogue filtering.
- Additional reporting formats.
- Cloud-based object storage for equipment photographs.
- Automated database migration management.

These are potential future enhancements, not features claimed as part of the current implementation.

---

## 20. Project Summary

MeasureHub demonstrates a structured approach to building an engineering measurements database using Rust, Axum and PostgreSQL.

The project combines a relational equipment data model with standardized measurement definitions, authenticated user submissions, reviewer-controlled publication, approved version snapshots, equipment photography and browser-generated PDF reports.

Its central design principle is that proposed information must remain separate from approved catalogue data until it has passed through the review process.

The result is a browser-based application that demonstrates backend API development, relational database design, asynchronous programming, authentication, role-based authorization, file handling, workflow management and frontend integration within a single project.
