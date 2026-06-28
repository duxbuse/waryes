# process-textures.ps1
# Sourced textures processing and procedural generator script

Add-Type -AssemblyName System.Drawing

$ArtifactDir = "C:\Users\duxbu\.gemini\antigravity\brain\e3e0c2fa-6257-43ad-9845-e14be392bfa0"
$WebPublicDir = Join-Path (Get-Location) "web\public\assets\textures"

# Find generated files
$GrassPath = Resolve-Path (Join-Path $ArtifactDir "grass_texture_*.png") | Select-Object -ExpandProperty Path -First 1
$RockPath = Resolve-Path (Join-Path $ArtifactDir "rock_texture_*.png") | Select-Object -ExpandProperty Path -First 1
$WaterPath = Resolve-Path (Join-Path $ArtifactDir "water_texture_*.png") | Select-Object -ExpandProperty Path -First 1
$RoadPath = Resolve-Path (Join-Path $ArtifactDir "asphalt_road_*.png") | Select-Object -ExpandProperty Path -First 1

Write-Host "Found source textures:"
Write-Host "  Grass: $GrassPath"
Write-Host "  Rock:  $RockPath"
Write-Host "  Water: $WaterPath"
Write-Host "  Road:  $RoadPath"

$Tiers = @{
    "low" = 128
    "medium" = 256
    "high" = 512
}

# Helper to create directory if not exists
function Ensure-Dir($dir) {
    if (-not (Test-Path $dir)) {
        New-Item -ItemType Directory -Path $dir -Force | Out-Null
    }
}

# Helper to draw brick pattern
function Draw-BrickPattern($size) {
    $bmp = New-Object System.Drawing.Bitmap($size, $size)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    
    # Base stone color
    $baseBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(100, 105, 110))
    $g.FillRectangle($baseBrush, 0, 0, $size, $size)
    
    # Draw bricks
    $brickPen = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(60, 62, 64), [Math]::Max(1, $size/128))
    $brickBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(120, 125, 130))
    
    $rows = 8
    $cols = 4
    $rh = $size / $rows
    $rw = $size / $cols
    
    for ($r = 0; $r -lt $rows; $r++) {
        $y = $r * $rh
        $offset = ($r % 2) * ($rw / 2)
        for ($c = -1; $c -le $cols; $c++) {
            $x = $c * $rw + $offset
            
            # Subtly vary brick color
            $rand = New-Object System.Random
            $shadeDiff = $rand.Next(-10, 10)
            $customBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(
                [Math]::Min(255, [Math]::Max(0, 120 + $shadeDiff)),
                [Math]::Min(255, [Math]::Max(0, 125 + $shadeDiff)),
                [Math]::Min(255, [Math]::Max(0, 130 + $shadeDiff))
            ))
            
            $g.FillRectangle($customBrush, $x + 1, $y + 1, $rw - 2, $rh - 2)
            $g.DrawRectangle($brickPen, $x, $y, $rw, $rh)
            $customBrush.Dispose()
        }
    }
    
    # Add texture noise
    $rand = New-Object System.Random
    for ($i = 0; $i -lt ($size * $size * 0.1); $i++) {
        $nx = $rand.Next(0, $size)
        $ny = $rand.Next(0, $size)
        $shade = $rand.Next(-15, 15)
        $color = $bmp.GetPixel($nx, $ny)
        $nr = [Math]::Min(255, [Math]::Max(0, $color.R + $shade))
        $ng = [Math]::Min(255, [Math]::Max(0, $color.G + $shade))
        $nb = [Math]::Min(255, [Math]::Max(0, $color.B + $shade))
        $bmp.SetPixel($nx, $ny, [System.Drawing.Color]::FromArgb($nr, $ng, $nb))
    }
    
    $baseBrush.Dispose()
    $brickPen.Dispose()
    $brickBrush.Dispose()
    $g.Dispose()
    return $bmp
}

# Helper to draw wall pattern
function Draw-WallPattern($size) {
    $bmp = New-Object System.Drawing.Bitmap($size, $size)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    
    # Base beige wall color
    $baseBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(212, 196, 168))
    $g.FillRectangle($baseBrush, 0, 0, $size, $size)
    
    # Concrete panels lines
    $linePen = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(160, 145, 120), [Math]::Max(1, $size/128))
    $g.DrawLine($linePen, 0, $size/2, $size, $size/2)
    $g.DrawLine($linePen, $size/2, 0, $size/2, $size)
    
    # Subtle stucco noise
    $rand = New-Object System.Random
    for ($i = 0; $i -lt ($size * $size * 0.05); $i++) {
        $nx = $rand.Next(0, $size)
        $ny = $rand.Next(0, $size)
        $shade = $rand.Next(-8, 8)
        $color = $bmp.GetPixel($nx, $ny)
        $nr = [Math]::Min(255, [Math]::Max(0, $color.R + $shade))
        $ng = [Math]::Min(255, [Math]::Max(0, $color.G + $shade))
        $nb = [Math]::Min(255, [Math]::Max(0, $color.B + $shade))
        $bmp.SetPixel($nx, $ny, [System.Drawing.Color]::FromArgb($nr, $ng, $nb))
    }
    
    $baseBrush.Dispose()
    $linePen.Dispose()
    $g.Dispose()
    return $bmp
}

# Helper to draw roof tile pattern
function Draw-RoofPattern($size) {
    $bmp = New-Object System.Drawing.Bitmap($size, $size)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    
    # Base red-brown color
    $baseBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(139, 69, 19))
    $g.FillRectangle($baseBrush, 0, 0, $size, $size)
    
    $tilePen = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(90, 40, 10), [Math]::Max(1, $size/128))
    
    # Draw horizontal shingle rows
    $rows = 12
    $rh = $size / $rows
    
    for ($r = 0; $r -lt $rows; $r++) {
        $y = $r * $rh
        # Color variety brush
        $rand = New-Object System.Random
        $shadeDiff = $rand.Next(-15, 15)
        $rowBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(
            [Math]::Min(255, [Math]::Max(0, 139 + $shadeDiff)),
            [Math]::Min(255, [Math]::Max(0, 69 + $shadeDiff / 2)),
            [Math]::Min(255, [Math]::Max(0, 19))
        ))
        
        $g.FillRectangle($rowBrush, 0, $y + 1, $size, $rh - 1)
        $g.DrawLine($tilePen, 0, $y, $size, $y)
        
        # Vertical dividers for shingles
        $offset = ($r % 2) * ($size / 16)
        for ($x = $offset; $x -lt $size; $x += ($size / 8)) {
            $g.DrawLine($tilePen, $x, $y, $x, $y + $rh)
        }
        $rowBrush.Dispose()
    }
    
    $baseBrush.Dispose()
    $tilePen.Dispose()
    $g.Dispose()
    return $bmp
}

# Helper to draw camo pattern
function Draw-CamoPattern($size) {
    $bmp = New-Object System.Drawing.Bitmap($size, $size)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    
    # Base olive green
    $baseBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(85, 107, 47))
    $g.FillRectangle($baseBrush, 0, 0, $size, $size)
    
    # Camo brushes
    $darkGreenBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(47, 79, 79))
    $khakiBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(189, 183, 107))
    $brownBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(139, 90, 43))
    
    # Draw organic camo shapes (overlapping ellipses)
    $rand = New-Object System.Random
    
    for ($i = 0; $i -lt 15; $i++) {
        $cx = $rand.Next(-$size/4, $size)
        $cy = $rand.Next(-$size/4, $size)
        $w = $rand.Next($size/4, $size/2)
        $h = $rand.Next($size/4, $size/2)
        
        $brush = $khakiBrush
        if ($i % 3 -eq 1) { $brush = $darkGreenBrush }
        elseif ($i % 3 -eq 2) { $brush = $brownBrush }
        
        $g.FillEllipse($brush, $cx, $cy, $w, $h)
    }
    
    # Add a metallic texture overlay (subtle grid/lines)
    $hexPen = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(30, 255, 255, 255), 1)
    for ($x = 0; $x -lt $size; $x += 16) {
        $g.DrawLine($hexPen, $x, 0, $x, $size)
        $g.DrawLine($hexPen, 0, $x, $size, $x)
    }
    
    $baseBrush.Dispose()
    $darkGreenBrush.Dispose()
    $khakiBrush.Dispose()
    $brownBrush.Dispose()
    $hexPen.Dispose()
    $g.Dispose()
    return $bmp
}

# Process each resolution tier
foreach ($tier in $Tiers.Keys) {
    $size = $Tiers[$tier]
    Write-Host "Processing tier: $tier ($size x $size)..."
    
    $terrainDir = Join-Path $WebPublicDir "$tier\terrain"
    $surfacesDir = Join-Path $WebPublicDir "$tier\surfaces"
    $buildingsDir = Join-Path $WebPublicDir "$tier\buildings"
    $unitsDir = Join-Path $WebPublicDir "$tier\units"
    
    Ensure-Dir $terrainDir
    Ensure-Dir $surfacesDir
    Ensure-Dir $buildingsDir
    Ensure-Dir $unitsDir
    
    # Helper to resize and save
    function Resize-And-Save($srcPath, $destPath, $size) {
        $src = [System.Drawing.Image]::FromFile($srcPath)
        $bmp = New-Object System.Drawing.Bitmap($size, $size)
        $g = [System.Drawing.Graphics]::FromImage($bmp)
        
        $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
        $g.DrawImage($src, 0, 0, $size, $size)
        
        $bmp.Save($destPath, [System.Drawing.Imaging.ImageFormat]::Png)
        
        $g.Dispose()
        $bmp.Dispose()
        $src.Dispose()
    }
    
    # 1. Grass
    Resize-And-Save $GrassPath (Join-Path $terrainDir "grass-albedo.webp") $size
    
    # 2. Rock
    Resize-And-Save $RockPath (Join-Path $terrainDir "rock-albedo.webp") $size
    
    # 3. Water
    Resize-And-Save $WaterPath (Join-Path $terrainDir "water-albedo.webp") $size
    
    # 4. Road
    Resize-And-Save $RoadPath (Join-Path $surfacesDir "road-albedo.webp") $size
    
    # 5. Bridge (Procedural Brick)
    $bridgeBmp = Draw-BrickPattern $size
    $bridgeBmp.Save((Join-Path $surfacesDir "bridge-albedo.webp"), [System.Drawing.Imaging.ImageFormat]::Png)
    $bridgeBmp.Dispose()
    
    # 6. Wall (Procedural Wall)
    $wallBmp = Draw-WallPattern $size
    $wallBmp.Save((Join-Path $buildingsDir "wall-albedo.webp"), [System.Drawing.Imaging.ImageFormat]::Png)
    $wallBmp.Dispose()
    
    # 7. Roof (Procedural Roof)
    $roofBmp = Draw-RoofPattern $size
    $roofBmp.Save((Join-Path $buildingsDir "roof-albedo.webp"), [System.Drawing.Imaging.ImageFormat]::Png)
    $roofBmp.Dispose()
    
    # 8. Units (Procedural Camo)
    $unitNames = @("infantry", "tank", "apc", "artillery", "aircraft", "recon", "transport", "support", "anti-air")
    foreach ($name in $unitNames) {
        $camoBmp = Draw-CamoPattern $size
        $camoBmp.Save((Join-Path $unitsDir "$name-albedo.webp"), [System.Drawing.Imaging.ImageFormat]::Png)
        $camoBmp.Dispose()
    }
}

Write-Host "Texture assets processed and saved successfully!"
