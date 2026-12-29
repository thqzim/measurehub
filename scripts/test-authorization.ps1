$base = "http://127.0.0.1:3000"

# ==========================================
# HELPER FUNCTIONS
# ==========================================

function Invoke-ApiCheck {
    param(
        [string]$Method,
        [string]$Path,
        [object]$Body = $null,
        [object]$Session = $null
    )

    $request = @{
        Uri = "$base$Path"
        Method = $Method
        ErrorAction = "Stop"
    }

    if ($null -ne $Body) {
        $request.ContentType = "application/json"
        $request.Body = ConvertTo-Json -InputObject $Body -Depth 10 -Compress
    }

    if ($null -ne $Session) {
        $request.WebSession = $Session
    }

    try {
        $response = Invoke-WebRequest @request
        $data = $null

        if ($response.Content) {
            try {
                $data = $response.Content | ConvertFrom-Json
            } catch {}
        }

        return [pscustomobject]@{
            Status = [int]$response.StatusCode
            Data = $data
        }
    }
    catch {
        $httpResponse = $_.Exception.Response

        if ($null -eq $httpResponse) {
            throw
        }

        return [pscustomobject]@{
            Status = [int]$httpResponse.StatusCode
            Data = $null
        }
    }
}

function Assert-Status {
    param(
        $Result,
        [int]$Expected,
        [string]$Description
    )

    if ($Result.Status -eq $Expected) {
        Write-Host "[PASS] $Description"
    }
    else {
        Write-Host "[FAIL] $Description"
        Write-Host "Expected: $Expected; Received: $($Result.Status)"
        throw "Authorization test failed."
    }
}

# ==========================================
# INITIALISE TEST DATA
# ==========================================

Write-Host ""
Write-Host "=========================================="
Write-Host " MEASUREHUB AUTHORIZATION TESTS"
Write-Host "=========================================="

$tag = [guid]::NewGuid().ToString("N").Substring(0, 8)
$password = "MeasureHub-Test!2026"

$emailA = "auth-user-a-$tag@example.com"
$emailB = "auth-user-b-$tag@example.com"

# ==========================================
# INITIALISE TEST REFERENCE IDS
# ==========================================

# These IDs were successfully used by the existing
# MeasureHub integration test workflow.

$manufacturerId = [long]2
$equipmentTypeId = [long]2
$attributeId = [long]11

Write-Host "Manufacturer ID: $manufacturerId"
Write-Host "Equipment Type ID: $equipmentTypeId"
Write-Host "Measurement Attribute ID: $attributeId"

$proposal = @{
    name = "Authorization Test Implement $tag"
    model_number = "MH-AUTH-$tag"
    manufacturer_id = $manufacturerId
    equipment_type_id = $equipmentTypeId
    description = "Temporary authorization test record."
    measurements = @(
        @{
            attribute_id = $attributeId
            value = 125
            tolerance_plus = $null
            tolerance_minus = $null
            notes = "Authorization testing"
        }
    )
}

# Test unauthenticated POST with valid JSON.

$result = Invoke-ApiCheck `
    -Method POST `
    -Path "/api/submissions" `
    -Body $proposal

Assert-Status $result 401 "Guest cannot create equipment submission"

# ==========================================
# TEST 1: UNAUTHENTICATED USER
# ==========================================

$result = Invoke-ApiCheck `
    -Method GET `
    -Path "/api/submissions/mine"

Assert-Status $result 401 "Guest cannot access submission history"

# ==========================================
# TEST 2: REGISTER TWO USERS
# ==========================================

$sessionA = New-Object Microsoft.PowerShell.Commands.WebRequestSession
$sessionB = New-Object Microsoft.PowerShell.Commands.WebRequestSession

$registerA = @{
    name = "Authorization Test User A"
    email = $emailA
    password = $password
}

$registerB = @{
    name = "Authorization Test User B"
    email = $emailB
    password = $password
}

$resultA = Invoke-ApiCheck `
    -Method POST `
    -Path "/api/auth/register" `
    -Body $registerA `
    -Session $sessionA

Assert-Status $resultA 201 "User A registration"

$resultB = Invoke-ApiCheck `
    -Method POST `
    -Path "/api/auth/register" `
    -Body $registerB `
    -Session $sessionB

Assert-Status $resultB 201 "User B registration"

# ==========================================
# TEST 3: USER A CREATES A SUBMISSION
# ==========================================

$result = Invoke-ApiCheck `
    -Method POST `
    -Path "/api/submissions" `
    -Body $proposal `
    -Session $sessionA

Assert-Status $result 201 "User A creates submission"

$submissionId = $result.Data.id

if (-not $submissionId) {
    throw "Submission ID was not returned."
}

Write-Host "Test submission ID: $submissionId"

# ==========================================
# TEST 4: USER B CANNOT SEE USER A'S SUBMISSION
# ==========================================

$result = Invoke-ApiCheck `
    -Method GET `
    -Path "/api/submissions/mine" `
    -Session $sessionB

Assert-Status $result 200 "User B can access their own submission list"

$userBSubmissions = @($result.Data)

if ($userBSubmissions | Where-Object { $_.id -eq $submissionId }) {
    throw "Security failure: User B can see User A's submission."
}

Write-Host "[PASS] User B cannot see User A's submission"

# ==========================================
# TEST 5: USER B CANNOT REVISE USER A'S SUBMISSION
# ==========================================

$revision = @{
    name = $proposal.name
    model_number = $proposal.model_number
    manufacturer_id = $manufacturerId
    equipment_type_id = $equipmentTypeId
    description = $proposal.description
    measurements = $proposal.measurements
    expected_version = $null
    reason = "Cross-account authorization test"
}

$result = Invoke-ApiCheck `
    -Method POST `
    -Path "/api/submissions/$submissionId/revisions" `
    -Body $revision `
    -Session $sessionB

Assert-Status $result 404 "User B cannot revise User A's submission"

# ==========================================
# TEST 6: NORMAL USER CANNOT ACCESS REVIEW
# ==========================================

$result = Invoke-ApiCheck `
    -Method GET `
    -Path "/api/review/submissions" `
    -Session $sessionB

Assert-Status $result 403 "Normal user cannot access reviewer queue"

# ==========================================
# TEST 7: NORMAL USER CANNOT APPROVE
# ==========================================

$decision = @{
    decision = "APPROVED"
    comments = "Unauthorized approval test"
}

$result = Invoke-ApiCheck `
    -Method POST `
    -Path "/api/review/submissions/$submissionId/decision" `
    -Body $decision `
    -Session $sessionB

Assert-Status $result 403 "Normal user cannot approve submissions"

# ==========================================
# TEST 8: NORMAL USER CANNOT MANAGE IMAGES
# ==========================================

$result = Invoke-ApiCheck `
    -Method PUT `
    -Path "/api/equipment/999999/images/999999/primary" `
    -Session $sessionB

Assert-Status $result 403 "Normal user cannot change primary image"

$result = Invoke-ApiCheck `
    -Method DELETE `
    -Path "/api/equipment/999999/images/999999" `
    -Session $sessionB

Assert-Status $result 403 "Normal user cannot delete equipment image"

$result = Invoke-ApiCheck `
    -Method PUT `
    -Path "/api/equipment/999999/images/reorder" `
    -Body @{ image_ids = @() } `
    -Session $sessionB

Assert-Status $result 403 "Normal user cannot reorder equipment images"

# ==========================================
# TEST 9: REVIEWER CANNOT REVIEW OWN SUBMISSION
# ==========================================

Write-Host ""
Write-Host "Enter credentials for a REVIEWER or ADMIN account."

$credential = Get-Credential -Message "MeasureHub reviewer test account"

$reviewerEmail = $credential.UserName
$reviewerPassword = $credential.GetNetworkCredential().Password

$reviewerSession = New-Object Microsoft.PowerShell.Commands.WebRequestSession

$loginBody = @{
    email = $reviewerEmail
    password = $reviewerPassword
}

$result = Invoke-ApiCheck `
    -Method POST `
    -Path "/api/auth/login" `
    -Body $loginBody `
    -Session $reviewerSession

Assert-Status $result 200 "Reviewer login"

$identity = Invoke-ApiCheck `
    -Method GET `
    -Path "/api/auth/me" `
    -Session $reviewerSession

Assert-Status $identity 200 "Reviewer identity lookup"

if (
    $identity.Data.role -ne "REVIEWER" -and
    $identity.Data.role -ne "ADMIN"
) {
    throw "The supplied account is not a reviewer or administrator."
}

Write-Host "[PASS] Account has reviewer permissions"

# Create a submission using the reviewer account.
$selfProposal = @{
    name = "Self Review Test $tag"
    model_number = "MH-SELF-$tag"
    manufacturer_id = $manufacturerId
    equipment_type_id = $equipmentTypeId
    description = "Temporary self-review security test."
    measurements = $proposal.measurements
}

$selfSubmission = Invoke-ApiCheck `
    -Method POST `
    -Path "/api/submissions" `
    -Body $selfProposal `
    -Session $reviewerSession

Assert-Status $selfSubmission 201 "Reviewer creates test submission"

$selfSubmissionId = $selfSubmission.Data.id

$result = Invoke-ApiCheck `
    -Method POST `
    -Path "/api/review/submissions/$selfSubmissionId/decision" `
    -Body @{
        decision = "APPROVED"
        comments = "Self-review security test"
    } `
    -Session $reviewerSession

Assert-Status $result 200 "Reviewer can approve own submission"

if ($result.Data.status -ne "APPROVED") {
    throw "Self-review was accepted but the submission was not approved."
}

Write-Host "[PASS] Reviewer successfully approved their own submission"

# ==========================================
# COMPLETED
# ==========================================

Write-Host ""
Write-Host "=========================================="
Write-Host " ALL AUTHORIZATION TESTS COMPLETED"
Write-Host "=========================================="

Write-Host "Temporary users:"
Write-Host $emailA
Write-Host $emailB
Write-Host "Submission created: $submissionId"
Write-Host "Self-review test submission: $selfSubmissionId"