param(
    [Parameter(Position = 0)]
    [ValidateSet("status", "pull", "push")]
    [string]$Action = "status",

    [string]$Message = "",

    [switch]$SkipTest
)

# Keep Continue so Git's normal progress messages on stderr don't abort Windows PowerShell 5.1;
# every command is explicitly checked via $LASTEXITCODE.
$ErrorActionPreference = "Continue"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
Push-Location $root

try {
    $branch = (git rev-parse --abbrev-ref HEAD).Trim()
    if (-not $branch) {
        throw "Thu muc hien tai chua khoi tao Git."
    }

    switch ($Action) {
        "status" {
            Write-Host "=== Trang thai dong bo Velo Browser ===" -ForegroundColor Cyan
            git fetch origin $branch 2>$null
            $counts = (git rev-list --left-right --count "HEAD...origin/$branch" 2>$null)
            if ($counts) {
                $parts = $counts.Trim() -split '\s+'
                Write-Host "Nhanh: $branch | Chua push: $($parts[0]) commit | Moi tren GitHub: $($parts[1]) commit"
            } else {
                Write-Host "Nhanh: $branch"
            }
            $st = git status --short
            if ($st) {
                Write-Host "File dang thay doi:"
                $st | ForEach-Object { Write-Host "  $_" }
            } else {
                Write-Host "Working tree sach (khong co thay doi chua luu)."
            }
        }

        "pull" {
            Write-Host "=== Dang keo code moi nhat tu origin/$branch ===" -ForegroundColor Cyan
            git pull --rebase --autostash origin $branch
            if ($LASTEXITCODE -ne 0) {
                throw "Gap xung dot (conflict) khi pull. Hay xu ly conflict roi chay: git rebase --continue"
            }
            Write-Host "Dong bo xong! Code may ban da la ban moi nhat." -ForegroundColor Green
        }

        "push" {
            if ([string]::IsNullOrWhiteSpace($Message)) {
                $Message = "sync: cap nhat $(Get-Date -Format 'yyyy-MM-dd HH:mm')"
            }

            if (-not $SkipTest) {
                Write-Host "=== Chay cargo test truoc khi push ===" -ForegroundColor Cyan
                cargo test
                if ($LASTEXITCODE -ne 0) {
                    throw "cargo test that bai! Sua loi truoc khi push len GitHub."
                }
            }

            Write-Host "=== Luu va dong bo len origin/$branch ===" -ForegroundColor Cyan
            git add .
            $staged = git diff --cached --name-only
            if ($staged) {
                git commit -m "$Message"
                if ($LASTEXITCODE -ne 0) {
                    throw "git commit that bai (kiem tra git config user.name / user.email)."
                }
            } else {
                Write-Host "Khong co thay doi moi de commit; chi dong bo voi remote..."
            }

            git pull --rebase origin $branch
            if ($LASTEXITCODE -ne 0) {
                throw "Gap xung dot khi gop voi code tren GitHub. Hay sua conflict roi chay: git rebase --continue && git push origin $branch"
            }

            git push origin $branch
            if ($LASTEXITCODE -ne 0) {
                throw "git push that bai."
            }
            Write-Host "Push thanh cong! Dong doi da co the chay .\scripts\sync.ps1 pull." -ForegroundColor Green
        }
    }
}
finally {
    Pop-Location
}
