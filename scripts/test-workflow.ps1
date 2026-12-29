param(
    [string]$BaseUrl = "http://127.0.0.1:3000",
    [string]$ReviewerEmail = ""
)

$ErrorActionPreference = "Stop"

# ==========================================
# TEST UTILITIES
# ==========================================

function Write-Pass($Message) {
    Write-Host "[PASS] $Message" -ForegroundColor Green
}

function Write-Info($Message) {
    Write-Host "[INFO] $Message" -ForegroundColor Cyan
}

function Assert-True($Condition, $Message) {
    if (-not $Condition) {
        throw "TEST FAILED: $Message"
    }
    Write-Pass $Message
}

function Assert-Equal($Actual, $Expected, $Message) {
    if ([string]$Actual -ne [string]$Expected) {
        throw "TEST FAILED: $Message. Expected '$Expected', got '$Actual'."
    }
    Write-Pass $Message
}

function Invoke-MhApi {
    param(
        [string]$Method,
        [string]$Path,
        [object]$Session,
        [object]$Body = $null,
        [int[]]$ExpectedStatus = @(200)
    )

    $requestParams = @{
        Uri             = "$BaseUrl$Path"
        Method          = $Method
        WebSession      = $Session
        UseBasicParsing = $true
        ErrorAction     = "Stop"
    }

    if ($null -ne $Body) {
        $requestParams.ContentType = "application/json"
        $requestParams.Body = ConvertTo-Json -InputObject $Body -Depth 20 -Compress
    }

    $raw = ""
    $status = 0


    try {
        $response = Invoke-WebRequest @requestParams
        if ($Path -match "/revisions$") {
    Write-Host "`nDEBUG: Revision request JSON:" -ForegroundColor Yellow
    Write-Host $requestParams.Body -ForegroundColor Gray
}
        $status = [int]$response.StatusCode
        $raw = [string]$response.Content
    }
    catch {
        $webResponse = $_.Exception.Response

        if ($null -eq $webResponse) {
            throw
        }

        if ($webResponse -is [System.Net.Http.HttpResponseMessage]) {
            $status = [int]$webResponse.StatusCode
            $raw = $webResponse.Content.ReadAsStringAsync().
                GetAwaiter().GetResult()
        }
                else {
            $status = [int]$webResponse.StatusCode
            $stream = $webResponse.GetResponseStream()

            if ($null -ne $stream) {
                $reader = New-Object System.IO.StreamReader($stream)
                $raw = $reader.ReadToEnd()
                $reader.Dispose()
            }
        }

        # Fall back to PowerShell error details if the response body is empty.
        if (
            [string]::IsNullOrWhiteSpace($raw) -and
            $null -ne $_.ErrorDetails -and
            -not [string]::IsNullOrWhiteSpace($_.ErrorDetails.Message)
        ) {
            $raw = $_.ErrorDetails.Message
        }
    }

    $data = $null

    if (-not [string]::IsNullOrWhiteSpace($raw)) {
        try {
            $data = ConvertFrom-Json -InputObject $raw -ErrorAction Stop
        }
        catch {
            $data = $raw
        }
    }

    if ($ExpectedStatus -notcontains $status) {
        throw "Unexpected HTTP status $status for $Method $Path. Response: $raw"
    }

    return [pscustomobject]@{
        StatusCode = $status
        Data       = $data
        Raw        = $raw
    }
}

# ==========================================
# INITIAL SETUP
# ==========================================

Write-Host ""
Write-Host "==========================================" -ForegroundColor Cyan
Write-Host " MEASUREHUB API INTEGRATION TESTS" -ForegroundColor Cyan
Write-Host "==========================================" -ForegroundColor Cyan
Write-Host ""

$normalSession = New-Object Microsoft.PowerShell.Commands.WebRequestSession
$reviewerSession = New-Object Microsoft.PowerShell.Commands.WebRequestSession

# Create unique test credentials.
$suffix = [Guid]::NewGuid().ToString("N").Substring(0, 8)

$testEmail = "measurehub-api-$suffix@example.com"
$testPassword = "MH-Test!$suffix-9z"
$testName = "MeasureHub API Test $suffix"
$modelNumber = "MH-API-$suffix"

Write-Info "Test user: $testEmail"
Write-Info "Base URL: $BaseUrl"

# ==========================================
# TEST 1: HEALTH AND DATABASE
# ==========================================

$health = Invoke-MhApi `
    -Method GET `
    -Path "/health" `
    -Session $normalSession

Write-Pass "API health endpoint responds."

$dbHealth = Invoke-MhApi `
    -Method GET `
    -Path "/db-health" `
    -Session $normalSession

Write-Pass "Database health endpoint responds."

# ==========================================
# TEST 2: PUBLIC REFERENCE DATA
# ==========================================

$manufacturersResult = Invoke-MhApi `
    -Method GET `
    -Path "/api/manufacturers" `
    -Session $normalSession

$typesResult = Invoke-MhApi `
    -Method GET `
    -Path "/api/equipment-types" `
    -Session $normalSession

$attributesResult = Invoke-MhApi `
    -Method GET `
    -Path "/api/measurement-attributes" `
    -Session $normalSession

$manufacturers = @($manufacturersResult.Data)
$types = @($typesResult.Data)
$attributes = @($attributesResult.Data)

Assert-True ($manufacturers.Count -gt 0) "Manufacturers endpoint returns records."
Assert-True ($types.Count -gt 0) "Equipment types endpoint returns records."
Assert-True ($attributes.Count -gt 0) "Measurement attributes endpoint returns records."

$manufacturer = $manufacturers[0]
$equipmentType = $types[0]
$attribute = $attributes[0]

# ==========================================
# TEST 3: REGISTER AND AUTHENTICATE USER
# ==========================================

$registerBody = @{
    name     = $testName
    email    = $testEmail
    password = $testPassword
}

$registerResult = Invoke-MhApi `
    -Method POST `
    -Path "/api/auth/register" `
    -Session $normalSession `
    -Body $registerBody `
    -ExpectedStatus @(200, 201)

Write-Pass "New test user registered."

# Log in explicitly so the test does not depend on registration
# automatically creating a session.
$loginResult = Invoke-MhApi `
    -Method POST `
    -Path "/api/auth/login" `
    -Session $normalSession `
    -Body @{
        email    = $testEmail
        password = $testPassword
    } `
    -ExpectedStatus @(200, 201)

Write-Pass "Normal user login works."

$currentUser = Invoke-MhApi `
    -Method GET `
    -Path "/api/auth/me" `
    -Session $normalSession

Assert-Equal $currentUser.Data.email $testEmail "Authenticated user identity is correct."

# ==========================================
# TEST 4: NORMAL USER PERMISSIONS
# ==========================================

$forbiddenResult = Invoke-MhApi `
    -Method GET `
    -Path "/api/review/submissions" `
    -Session $normalSession `
    -ExpectedStatus @(403)

Assert-Equal $forbiddenResult.StatusCode 403 "Normal user cannot access the reviewer queue."

# ==========================================
# TEST 5: CREATE NEW EQUIPMENT SUBMISSION
# ==========================================

$newSubmission = @{
    name              = "API Integration Test Implement"
    model_number      = $modelNumber
    manufacturer_id   = [long]$manufacturer.id
    equipment_type_id = [long]$equipmentType.id
    description       = "Created by automated MeasureHub API tests."
    measurements = @(
    @{
        attribute_id = [long]$attribute.id
        value        = 125
        notes        = "Revised automated test measurement"
    }
)
}

$created = Invoke-MhApi `
    -Method POST `
    -Path "/api/submissions" `
    -Session $normalSession `
    -Body $newSubmission `
    -ExpectedStatus @(200, 201)

$submissionId = [long]$created.Data.id

Assert-True ($submissionId -gt 0) "New equipment submission created."
Assert-Equal $created.Data.status "PENDING" "New submission starts as PENDING."

# ==========================================
# TEST 6: REVIEWER LOGIN
# ==========================================

if ([string]::IsNullOrWhiteSpace($ReviewerEmail)) {
    $ReviewerEmail = Read-Host "Enter your REVIEWER account email"
}

$securePassword = Read-Host "Enter your REVIEWER account password" -AsSecureString

$bstr = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($securePassword)

try {
    $reviewerPassword = [Runtime.InteropServices.Marshal]::PtrToStringBSTR($bstr)
}
finally {
    [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($bstr)
}

$reviewerLogin = Invoke-MhApi `
    -Method POST `
    -Path "/api/auth/login" `
    -Session $reviewerSession `
    -Body @{
        email    = $ReviewerEmail
        password = $reviewerPassword
    } `
    -ExpectedStatus @(200, 201)

$reviewerMe = Invoke-MhApi `
    -Method GET `
    -Path "/api/auth/me" `
    -Session $reviewerSession

Assert-True (
    $reviewerMe.Data.role -in @("REVIEWER", "ADMIN")
) "Reviewer account has reviewer permissions."

$reviewerPassword = $null
$securePassword = $null

# ==========================================
# TEST 7: REVIEWER REQUESTS CHANGES
# ==========================================

$queue = Invoke-MhApi `
    -Method GET `
    -Path "/api/review/submissions" `
    -Session $reviewerSession

$queueItem = @($queue.Data) |
    Where-Object { [long]$_.id -eq $submissionId } |
    Select-Object -First 1

Assert-True ($null -ne $queueItem) "New submission appears in reviewer queue."

$needsChanges = Invoke-MhApi `
    -Method POST `
    -Path "/api/review/submissions/$submissionId/decision" `
    -Session $reviewerSession `
    -Body @{
        decision = "NEEDS_CHANGES"
        comments = "Automated test: please clarify the equipment description."
    }

Assert-Equal $needsChanges.Data.status "NEEDS_CHANGES" "Reviewer can request changes."

# ==========================================
# TEST 8: USER REVISES AND RESUBMITS
# ==========================================

$mine = Invoke-MhApi `
    -Method GET `
    -Path "/api/submissions/mine" `
    -Session $normalSession

$mySubmission = @($mine.Data) |
    Where-Object { [long]$_.id -eq $submissionId } |
    Select-Object -First 1

Assert-Equal $mySubmission.status "NEEDS_CHANGES" "User can see NEEDS_CHANGES status."

$revisionPayload = @{
    name              = $newSubmission.name
    model_number      = $newSubmission.model_number
    manufacturer_id   = $newSubmission.manufacturer_id
    equipment_type_id = $newSubmission.equipment_type_id
    description       = "Updated description after reviewer feedback."
    measurements      = @(
        @{
            attribute_id    = [long]$attribute.id
            value           = 125
            tolerance_plus  = $null
            tolerance_minus = $null
            notes           = "Revised automated test measurement"
        }
    )
    reason = "Updated description and measurement as requested."
}

$revision = Invoke-MhApi `
    -Method POST `
    -Path "/api/submissions/$submissionId/revisions" `
    -Session $normalSession `
    -Body $revisionPayload `
    -ExpectedStatus @(200, 201)

Assert-Equal $revision.Data.revision_number 2 "Resubmission creates revision 2."
Assert-Equal $revision.Data.status "PENDING" "Resubmission returns to PENDING."

# ==========================================
# TEST 9: REVIEWER APPROVES NEW EQUIPMENT
# ==========================================

$queue = Invoke-MhApi `
    -Method GET `
    -Path "/api/review/submissions" `
    -Session $reviewerSession

$queueItem = @($queue.Data) |
    Where-Object { [long]$_.id -eq $submissionId } |
    Select-Object -First 1

Assert-True ($null -ne $queueItem) "Revised submission returns to reviewer queue."
Assert-Equal $queueItem.revision_number 2 "Reviewer queue displays latest revision."

$approved = Invoke-MhApi `
    -Method POST `
    -Path "/api/review/submissions/$submissionId/decision" `
    -Session $reviewerSession `
    -Body @{
        decision = "APPROVED"
        comments = "Approved by automated integration test."
    }

$equipmentId = [long]$approved.Data.resulting_equipment_id

Assert-True ($equipmentId -gt 0) "Approval creates an equipment record."
Assert-Equal $approved.Data.status "APPROVED" "New equipment submission is approved."

# ==========================================
# TEST 10: VERIFY NEW EQUIPMENT
# ==========================================

$equipment = Invoke-MhApi `
    -Method GET `
    -Path "/api/equipment/$equipmentId" `
    -Session $normalSession

Assert-Equal $equipment.Data.current_version 1 "New equipment starts at version 1."
Assert-Equal $equipment.Data.model_number $modelNumber "Approved equipment appears in catalogue API."

$versions = Invoke-MhApi `
    -Method GET `
    -Path "/api/equipment/$equipmentId/versions" `
    -Session $normalSession

Assert-True ($versions.Data.Count -eq 1) "Initial equipment version snapshot exists."

# ==========================================
# TEST 11: CREATE EDIT REQUEST
# ==========================================

$editPayload = @{
    name              = "API Integration Test Implement Updated"
    model_number      = $modelNumber
    manufacturer_id   = [long]$manufacturer.id
    equipment_type_id = [long]$equipmentType.id
    description       = "Updated through automated edit workflow."
    measurements      = @(
        @{
            attribute_id    = [long]$attribute.id
            value           = 150
            tolerance_plus  = $null
            tolerance_minus = $null
            notes           = "Approved edit test measurement"
        }
    )
    expected_version = 1
    reason = "Automated test of approved equipment edit workflow."
}

$editCreated = Invoke-MhApi `
    -Method POST `
    -Path "/api/equipment/$equipmentId/edit-requests" `
    -Session $normalSession `
    -Body $editPayload `
    -ExpectedStatus @(200, 201)

$editSubmissionId = [long]$editCreated.Data.id

Assert-True ($editSubmissionId -gt 0) "Edit request created."

# ==========================================
# TEST 12: APPROVE EDIT REQUEST
# ==========================================

$queue = Invoke-MhApi `
    -Method GET `
    -Path "/api/review/submissions" `
    -Session $reviewerSession

$editQueueItem = @($queue.Data) |
    Where-Object { [long]$_.id -eq $editSubmissionId } |
    Select-Object -First 1

Assert-True ($null -ne $editQueueItem) "Edit request appears in reviewer queue."

$editApproved = Invoke-MhApi `
    -Method POST `
    -Path "/api/review/submissions/$editSubmissionId/decision" `
    -Session $reviewerSession `
    -Body @{
        decision = "APPROVED"
        comments = "Approved by automated integration test."
    }

Assert-Equal $editApproved.Data.resulting_equipment_id $equipmentId "Edit approval updates the original equipment."

# ==========================================
# TEST 13: VERIFY VERSION HISTORY
# ==========================================

$updatedEquipment = Invoke-MhApi `
    -Method GET `
    -Path "/api/equipment/$equipmentId" `
    -Session $normalSession

Assert-Equal $updatedEquipment.Data.current_version 2 "Approved edit increments equipment version."

Assert-Equal `
    $updatedEquipment.Data.name `
    "API Integration Test Implement Updated" `
    "Approved equipment name is updated."

$versions = Invoke-MhApi `
    -Method GET `
    -Path "/api/equipment/$equipmentId/versions" `
    -Session $normalSession

Assert-True ($versions.Data.Count -eq 2) "Both approved equipment versions are preserved."

# ==========================================
# TEST 14: IMAGE API
# ==========================================

$images = Invoke-MhApi `
    -Method GET `
    -Path "/api/equipment/$equipmentId/images" `
    -Session $normalSession

Write-Pass "Equipment image listing endpoint is accessible."

# ==========================================
# TEST 15: REVIEW HISTORY
# ==========================================

$mineAfterApproval = Invoke-MhApi `
    -Method GET `
    -Path "/api/submissions/mine" `
    -Session $normalSession

$finalNewSubmission = @($mineAfterApproval.Data) |
    Where-Object { [long]$_.id -eq $submissionId } |
    Select-Object -First 1

Assert-Equal $finalNewSubmission.status "APPROVED" "User sees final approved submission status."

Assert-True (
    $finalNewSubmission.review_history.Count -ge 2
) "Submission preserves multiple reviewer decisions."

# ==========================================
# FINISH
# ==========================================

Write-Host ""
Write-Host "==========================================" -ForegroundColor Green
Write-Host " ALL INTEGRATION TESTS COMPLETED" -ForegroundColor Green
Write-Host "==========================================" -ForegroundColor Green

Write-Host ""
Write-Host "Created test user: $testEmail"
Write-Host "Created submission: $submissionId"
Write-Host "Created edit request: $editSubmissionId"
Write-Host "Created equipment: $equipmentId"
Write-Host "Final equipment version: $($updatedEquipment.Data.current_version)"
Write-Host ""
Write-Host "The test records have been retained in PostgreSQL."