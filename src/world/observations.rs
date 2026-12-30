//! Machine-readable measurements of a loaded world, including the same
//! vehicle wear and partial storm the visitor sees. Never a save format.
//! One row per original site, structural bay and vehicle. All IDs zero based.
use super::streets;
use crate::clock::Session;
use district::{Climate, H, STEP, STRATA, W};
use serde::Serialize;
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

#[derive(Serialize)]
struct MeasuredSite {
    site: usize,
    x_m: f32,
    z_m: f32,
    surface: String,
    lot: Option<usize>,
    grade_m: f32,
    displaced_m: f32,
    sag_m: f32,
    mineral_m: f32,
    humus_kg_m2: f32,
    breakup: f32,
    cover_mm: f32,
    steel_mm: f32,
    glass_loss: f32,
    rubber_loss: f32,
    brine: f32,
    marsh: district::Marsh,
    sill_m: f32,
    flooded: bool,
    depth_m: f32,
    wet: f32,
    pond_mm: f32,
    snow_water_mm: f32,
    snow_depth_mm: f32,
    snow_density_kg_m3: Option<f32>,
    branch_snow_mm: f32,
    canopy_mm: f32,
    basement_mm: f32,
    groundwater_mm: f32,
    lifetime: u16,
    species: Option<String>,
    age_years: f32,
    dbh_cm: f32,
    top_m: f32,
    wood_kg: f32,
    cause: String,
    death_month: u32,
}

fn measure(s: &Session) -> io::Result<Value> {
    let now = &s.snapshot;
    if now.version < STRATA {
        return Err(io::Error::other(
            "Readings require a world with the landscape model",
        ));
    }
    let map = &s.map;
    let climate = now.climate;
    let water = s.shutter_water();
    let w = climate.weather(map.seed, s.shown);
    let tide = climate.harbour(s.shown);
    let stage = climate.sea_level_m(s.shown);
    let inundation = climate.has_gauge() || climate == Climate::Exposed;
    let mut sites = Vec::with_capacity(district::CELLS);
    for (i, site) in map.sites.iter().enumerate() {
        let b = &now.land.bed[i];
        let r = &now.remains[i];
        let c = &now.cells[i];
        let current = &water[i];
        let [x, z] = district::center(i);
        let grade = site.surface.height() + now.land.elevation(x, z);
        let flooded = inundation && b.sill_m <= stage;
        let stem = &b.stand;
        let sp = c.species(site);
        sites.push(MeasuredSite {
            site: i,
            x_m: x,
            z_m: z,
            surface: format!("{:?}", site.surface),
            lot: site.lot,
            grade_m: grade,
            displaced_m: b.rise_m,
            sag_m: b.sag_m,
            mineral_m: b.thickness(),
            humus_kg_m2: b.humus,
            breakup: r.breakup,
            cover_mm: r.cover_mm,
            steel_mm: r.loss_mm,
            glass_loss: r.glass,
            rubber_loss: r.rubber,
            brine: b.brine,
            marsh: b.marsh,
            sill_m: b.sill_m,
            flooded,
            depth_m: if flooded { (stage - grade).max(0.) } else { 0. },
            wet: current.wet,
            pond_mm: current.pool,
            snow_water_mm: current.snow,
            snow_depth_mm: current.snow_depth_mm(),
            snow_density_kg_m3: (current.cycle.snow_density_kg_m3 > 0.)
                .then_some(current.cycle.snow_density_kg_m3),
            branch_snow_mm: current.cycle.branch_snow_mm,
            canopy_mm: current.cycle.canopy_mm,
            basement_mm: current.cycle.basement_mm,
            groundwater_mm: current.groundwater,
            lifetime: c.cohort.generation,
            species: (c.tree > 0.).then(|| format!("{sp:?}")),
            age_years: c.age,
            dbh_cm: stem.dbh_cm,
            top_m: if c.tree > 0. { stem.height_m(sp) } else { 0. },
            wood_kg: stem.wood_kg,
            cause: format!("{:?}", stem.cause),
            death_month: stem.died,
        });
    }
    let mut bays = Vec::new();
    for (id, lot) in map.lots.iter().enumerate() {
        for (k, bay) in now.buildings[id].iter().enumerate() {
            let latest = now
                .failures
                .iter()
                .rev()
                .find(|f| f.lot == id && f.bay == k);
            let frame = bay.frame;
            bays.push(json!({
                "lot":id,"bay":k,"building":format!("{:?}",lot.style),"block":lot.block,
                "x_m":lot.x+if k%2==0{-0.5}else{0.5}*lot.w,
                "z_m":lot.z+if k<2{-0.5}else{0.5}*lot.d,
                "width_m":lot.w,"depth_m":lot.d,
                "initial":lot.floors,"floors":bay.levels,
                "foot":lot.feet[k],"roof":lot.roof[k],
                "settlement_m":frame.settlement_m,
                "governing":if bay.levels==0{None}else{Some(frame.critical)},
                "load":bay.demand,"capacity":bay.capacity,"level":frame.level,
                "pressure":frame.audit.driver, "crack":bay.crack, "spall":bay.spall,
                "corrosion":bay.corrosion,"rot":bay.rot,
                "last_loss_s":latest.map(|f|f.time),
                "last_member":latest.map(|f|f.fracture.member),
            }));
        }
    }
    let station=(climate==Climate::Hourly).then(||{
        let sample=district::Station::at(s.shown);
        json!({"temp_c":sample.temp_c,"speed_ms":sample.wind_ms,"direction_deg":sample.direction_deg,
            "gust_ms":sample.gust_ms,"pressure_kpa":sample.pressure_kpa,"relative_humidity":sample.humidity,
            "visibility_km":sample.visibility_km,"rain_rate_mm_h":sample.rate_mm_h,"estimated_timing":sample.estimated_rain})
    });
    let air = json!({"temp_c":w.temp_c,"rain_mm_h":w.rain_mm_h,"solid_fraction":w.solid_fraction,"hour":w.hour,"wind_ms":w.wind_ms,"cloud":w.cloud,"daylight":w.daylight});
    let harbour = json!({"stage_m":stage,"tide_source":format!("{:?}",tide.source),
        "inundation_enabled":inundation,
        "station_date":climate.archived().then_some([tide.year,u16::from(tide.month),u16::from(tide.date),tide.minute])});
    Ok(json!({
        "format":1, "model":now.version, "seed":map.seed.to_string(), "trial":now.trial,
        "climate":climate, "seconds":s.shown, "committed_seconds":s.shown/STEP*STEP,
        "width":W,"height":H,"pitch_m":district::CELL_M,
        "air":air, "station":station,"harbour":harbour,
        "vehicles":streets::fixtures::vehicles(map,now),
        "bays":bays,"sites":sites,
    }))
}

pub(crate) fn write(s: &Session, path: &Path) -> io::Result<()> {
    let readings = measure(s)?;
    let bytes = serde_json::to_vec(&readings)?;
    let mut file = fs::File::create_new(path)?;
    file.write_all(&bytes)?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    use district::{DEFAULT_SEED, Timeline};

    #[test]
    fn all_public_readings_are_at_the_same_shutter_and_preserve_the_point() {
        let mut t = Timeline::scenario(DEFAULT_SEED, Climate::Hourly);
        t.seek(7193);
        let s = Session::new(t);
        let prior = s.snapshot_for_save();
        let v = measure(&s).unwrap();
        let sites = v["sites"].as_array().unwrap();
        assert_eq!(sites.len(), district::CELLS);
        assert_eq!(v["seconds"], 7193);
        assert_eq!(v["committed_seconds"], 0);
        assert!(v["station"].is_object());
        assert_eq!(v["bays"].as_array().unwrap().len(), s.map.lots.len() * 4);
        let cars = v["vehicles"].as_array().unwrap();
        assert_eq!(cars.iter().filter(|c| c["kind"] == "Tram").count(), 2);
        assert!(cars.iter().all(|c| c["standing"] == true));
        for (row, c) in sites.iter().zip(s.shutter_water()) {
            assert_eq!(row["pond_mm"].as_f64().unwrap() as f32, c.pool);
            assert_eq!(row["snow_water_mm"].as_f64().unwrap() as f32, c.snow);
        }
        assert_eq!(prior, s.snapshot_for_save());
    }
}
