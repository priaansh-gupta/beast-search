// SPDX-License-Identifier: AGPL-3.0-only
#![forbid(unsafe_code)]
//! Zero-key biomedical & structural biology REST parsers and fetchers (`SCI-01`).
//!
//! Covers:
//! - **PubChem PUG REST** (`pubchem.ncbi.nlm.nih.gov`): compound properties, SMILES, formula, MW
//! - **UniProt REST** (`rest.uniprot.org`): protein entries, gene names, organism, GO/function summary
//! - **ChEMBL REST** (`www.ebi.ac.uk/chembl/api/data`): molecule & target bioactivity summaries
//! - **RCSB PDB Data API** (`data.rcsb.org/rest/v1/core/entry`): title, method, resolution, release date
//!
//! Every record carries a `source_url` and [`BIO_DISCLAIMER`].

use bs_core::traits::Fetcher;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::types::{SocialError, SocialResult};
use crate::util::{API_MAX_RETRIES, api_get, encode_param, fetch_json_with_retry, truncate_chars};

/// Informational disclaimer attached to every biomedical lookup record.
pub const BIO_DISCLAIMER: &str = "Informational public scientific database record only. Not medical, clinical, or prescribing advice; verify against primary literature and official regulatory sources.";

/// PubChem PUG REST compound summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PubChemCompound {
    /// PubChem Compound ID (CID).
    pub cid: u64,
    /// Common title/name if provided.
    pub title: Option<String>,
    /// Molecular formula (e.g. `"C9H8O4"`).
    pub molecular_formula: Option<String>,
    /// Molecular weight string (e.g. `"180.16"`).
    pub molecular_weight: Option<String>,
    /// Canonical SMILES string.
    pub canonical_smiles: Option<String>,
    /// IUPAC systematic name.
    pub iupac_name: Option<String>,
    /// Standard InChIKey.
    pub inchi_key: Option<String>,
    /// Canonical PubChem landing URL.
    pub source_url: String,
    /// Informational disclaimer.
    pub disclaimer: String,
}

/// UniProtKB protein entry summary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UniProtEntry {
    /// Primary UniProt accession (e.g. `"P04637"`).
    pub accession: String,
    /// UniProt entry name (e.g. `"P53_HUMAN"`).
    pub entry_name: Option<String>,
    /// Recommended protein name.
    pub protein_name: String,
    /// Associated gene symbols.
    pub gene_names: Vec<String>,
    /// Source organism scientific name.
    pub organism: Option<String>,
    /// Truncated functional summary comment.
    pub function_summary: Option<String>,
    /// Selected Gene Ontology (GO) molecular function terms.
    pub go_terms: Vec<String>,
    /// Canonical UniProt landing URL.
    pub source_url: String,
    /// Informational disclaimer.
    pub disclaimer: String,
}

/// ChEMBL molecule & bioactivity summary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChemblSummary {
    /// ChEMBL molecule identifier (e.g. `"CHEMBL25"`).
    pub chembl_id: String,
    /// Preferred name (e.g. `"ASPIRIN"`).
    pub pref_name: Option<String>,
    /// Molecule type (e.g. `"Small molecule"`).
    pub molecule_type: Option<String>,
    /// Maximum clinical development phase (`0.0..=4.0`).
    pub max_phase: Option<f64>,
    /// Molecular formula.
    pub formula: Option<String>,
    /// Canonical SMILES string.
    pub smiles: Option<String>,
    /// Compact bioactivity summary (populated when fetched with activity records).
    pub bioactivity_summary: Option<String>,
    /// Canonical ChEMBL report card URL.
    pub source_url: String,
    /// Informational disclaimer.
    pub disclaimer: String,
}

/// RCSB Protein Data Bank (PDB) entry metadata.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PdbEntry {
    /// 4-character PDB ID (uppercase).
    pub pdb_id: String,
    /// Structure title.
    pub title: String,
    /// Primary experimental method (e.g. `"X-RAY DIFFRACTION"`).
    pub experimental_method: Option<String>,
    /// Combined resolution in Angstroms if reported.
    pub resolution_angstrom: Option<f64>,
    /// Initial release date (`YYYY-MM-DD` or ISO timestamp prefix).
    pub release_date: Option<String>,
    /// Canonical RCSB PDB structure URL.
    pub source_url: String,
    /// Informational disclaimer.
    pub disclaimer: String,
}

/// Parses a PubChem PUG REST property JSON response into [`PubChemCompound`] records.
pub fn parse_pubchem_compound_json(json: &str) -> SocialResult<Vec<PubChemCompound>> {
    let val: Value = serde_json::from_str(json).map_err(|e| SocialError::Parse {
        source_name: "pubchem".to_string(),
        detail: e.to_string(),
    })?;
    let props = val
        .pointer("/PropertyTable/Properties")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut out = Vec::new();
    for p in props {
        let Some(cid) = p.get("CID").and_then(Value::as_u64) else {
            continue;
        };
        let get_s = |k: &str| p.get(k).and_then(Value::as_str).map(str::to_string);
        let molecular_weight = p.get("MolecularWeight").and_then(|v| {
            v.as_str()
                .map(str::to_string)
                .or_else(|| v.as_f64().map(|f| format!("{f:.2}")))
        });
        out.push(PubChemCompound {
            cid,
            title: get_s("Title"),
            molecular_formula: get_s("MolecularFormula"),
            molecular_weight,
            canonical_smiles: get_s("CanonicalSMILES").or_else(|| get_s("ConnectivitySMILES")),
            iupac_name: get_s("IUPACName"),
            inchi_key: get_s("InChIKey"),
            source_url: format!("https://pubchem.ncbi.nlm.nih.gov/compound/{cid}"),
            disclaimer: BIO_DISCLAIMER.to_string(),
        });
    }
    Ok(out)
}

/// Fetches compound properties from PubChem PUG REST by compound name.
pub async fn fetch_pubchem_compound(
    fetcher: &dyn Fetcher,
    name: &str,
) -> SocialResult<Vec<PubChemCompound>> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    let url = format!(
        "https://pubchem.ncbi.nlm.nih.gov/rest/pug/compound/name/{}/property/Title,MolecularFormula,MolecularWeight,CanonicalSMILES,IUPACName,InChIKey/JSON",
        encode_param(trimmed)
    );
    let val: Value =
        fetch_json_with_retry(fetcher, api_get(url), "pubchem", API_MAX_RETRIES).await?;
    parse_pubchem_compound_json(&val.to_string())
}

/// Parses a UniProtKB REST JSON search response into [`UniProtEntry`] records.
pub fn parse_uniprot_json(json: &str, limit: usize) -> SocialResult<Vec<UniProtEntry>> {
    let val: Value = serde_json::from_str(json).map_err(|e| SocialError::Parse {
        source_name: "uniprot".to_string(),
        detail: e.to_string(),
    })?;
    let results = val
        .get("results")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut out = Vec::new();
    for entry in results.iter().take(limit.clamp(1, 25)) {
        let Some(accession) = entry
            .get("primaryAccession")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let entry_name = entry
            .get("uniProtkbId")
            .and_then(Value::as_str)
            .map(str::to_string);
        let protein_name = entry
            .pointer("/proteinDescription/recommendedName/fullName/value")
            .or_else(|| entry.pointer("/proteinDescription/submissionNames/0/fullName/value"))
            .and_then(Value::as_str)
            .unwrap_or("Unnamed protein")
            .to_string();
        let gene_names: Vec<String> = entry
            .get("genes")
            .and_then(Value::as_array)
            .map(|genes| {
                genes
                    .iter()
                    .filter_map(|g| g.pointer("/geneName/value").and_then(Value::as_str))
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let organism = entry
            .pointer("/organism/scientificName")
            .and_then(Value::as_str)
            .map(str::to_string);
        let function_summary =
            entry
                .get("comments")
                .and_then(Value::as_array)
                .and_then(|comments| {
                    comments.iter().find_map(|c| {
                        if c.get("commentType").and_then(Value::as_str) == Some("FUNCTION") {
                            c.pointer("/texts/0/value")
                                .and_then(Value::as_str)
                                .map(|s| truncate_chars(s.trim(), 500))
                        } else {
                            None
                        }
                    })
                });
        let go_terms: Vec<String> = entry
            .get("uniProtKBCrossReferences")
            .and_then(Value::as_array)
            .map(|xrefs| {
                xrefs
                    .iter()
                    .filter(|x| x.get("database").and_then(Value::as_str) == Some("GO"))
                    .filter_map(|x| {
                        let id = x.get("id").and_then(Value::as_str)?;
                        let term =
                            x.get("properties")
                                .and_then(Value::as_array)
                                .and_then(|props| {
                                    props.iter().find_map(|p| {
                                        (p.get("key").and_then(Value::as_str) == Some("GoTerm"))
                                            .then(|| p.get("value").and_then(Value::as_str))
                                            .flatten()
                                    })
                                });
                        Some(match term {
                            Some(t) => format!("{id} ({t})"),
                            None => id.to_string(),
                        })
                    })
                    .take(8)
                    .collect()
            })
            .unwrap_or_default();

        out.push(UniProtEntry {
            accession: accession.to_string(),
            entry_name,
            protein_name,
            gene_names,
            organism,
            function_summary,
            go_terms,
            source_url: format!("https://www.uniprot.org/uniprotkb/{accession}/entry"),
            disclaimer: BIO_DISCLAIMER.to_string(),
        });
    }
    Ok(out)
}

/// Searches UniProtKB proteins via the zero-key REST API.
pub async fn fetch_uniprot(
    fetcher: &dyn Fetcher,
    query: &str,
    limit: usize,
) -> SocialResult<Vec<UniProtEntry>> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    let size = limit.clamp(1, 25);
    let url = format!(
        "https://rest.uniprot.org/uniprotkb/search?query={}&format=json&size={size}&fields=accession,id,protein_name,gene_names,organism_name,cc_function,go_f",
        encode_param(trimmed)
    );
    let val: Value =
        fetch_json_with_retry(fetcher, api_get(url), "uniprot", API_MAX_RETRIES).await?;
    parse_uniprot_json(&val.to_string(), size)
}

/// Parses a ChEMBL molecule search JSON response into [`ChemblSummary`] records.
pub fn parse_chembl_molecules_json(json: &str, limit: usize) -> SocialResult<Vec<ChemblSummary>> {
    let val: Value = serde_json::from_str(json).map_err(|e| SocialError::Parse {
        source_name: "chembl".to_string(),
        detail: e.to_string(),
    })?;
    let molecules = val
        .get("molecules")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut out = Vec::new();
    for m in molecules.iter().take(limit.clamp(1, 25)) {
        let Some(chembl_id) = m
            .get("molecule_chembl_id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        else {
            continue;
        };
        let max_phase = m.get("max_phase").and_then(|v| {
            v.as_f64()
                .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))
        });
        out.push(ChemblSummary {
            chembl_id: chembl_id.to_string(),
            pref_name: m
                .get("pref_name")
                .and_then(Value::as_str)
                .map(str::to_string),
            molecule_type: m
                .get("molecule_type")
                .and_then(Value::as_str)
                .map(str::to_string),
            max_phase,
            formula: m
                .pointer("/molecule_properties/full_molformula")
                .and_then(Value::as_str)
                .map(str::to_string),
            smiles: m
                .pointer("/molecule_structures/canonical_smiles")
                .and_then(Value::as_str)
                .map(str::to_string),
            bioactivity_summary: None,
            source_url: format!("https://www.ebi.ac.uk/chembl/compound_report_card/{chembl_id}/"),
            disclaimer: BIO_DISCLAIMER.to_string(),
        });
    }
    Ok(out)
}

/// Parses ChEMBL bioactivity JSON into compact human-readable measurement lines.
pub fn parse_chembl_activities_json(json: &str, limit: usize) -> SocialResult<Vec<String>> {
    let val: Value = serde_json::from_str(json).map_err(|e| SocialError::Parse {
        source_name: "chembl".to_string(),
        detail: e.to_string(),
    })?;
    let acts = val
        .get("activities")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let mut lines = Vec::new();
    for a in acts.iter().take(limit.clamp(1, 10)) {
        let target = a
            .get("target_pref_name")
            .and_then(Value::as_str)
            .unwrap_or("target");
        let stype = a
            .get("standard_type")
            .and_then(Value::as_str)
            .unwrap_or("activity");
        let rel = a
            .get("standard_relation")
            .and_then(Value::as_str)
            .unwrap_or("=");
        let sval = a
            .get("standard_value")
            .and_then(Value::as_str)
            .unwrap_or("?");
        let units = a
            .get("standard_units")
            .and_then(Value::as_str)
            .unwrap_or("");
        lines.push(
            format!("{target}: {stype} {rel} {sval} {units}")
                .trim()
                .to_string(),
        );
    }
    Ok(lines)
}

/// Searches ChEMBL molecules by text query.
pub async fn fetch_chembl_molecules(
    fetcher: &dyn Fetcher,
    query: &str,
    limit: usize,
) -> SocialResult<Vec<ChemblSummary>> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Err(SocialError::EmptyQuery);
    }
    let cap = limit.clamp(1, 25);
    let url = format!(
        "https://www.ebi.ac.uk/chembl/api/data/molecule/search.json?q={}&limit={cap}",
        encode_param(trimmed)
    );
    let val: Value =
        fetch_json_with_retry(fetcher, api_get(url), "chembl", API_MAX_RETRIES).await?;
    parse_chembl_molecules_json(&val.to_string(), cap)
}

/// Parses an RCSB PDB Data API core entry JSON document into a [`PdbEntry`].
pub fn parse_rcsb_pdb_json(json: &str) -> SocialResult<PdbEntry> {
    let val: Value = serde_json::from_str(json).map_err(|e| SocialError::Parse {
        source_name: "rcsb_pdb".to_string(),
        detail: e.to_string(),
    })?;
    let pdb_id = val
        .get("rcsb_id")
        .or_else(|| val.pointer("/entry/id"))
        .and_then(Value::as_str)
        .map(|s| s.trim().to_ascii_uppercase())
        .filter(|s| !s.is_empty())
        .ok_or_else(|| SocialError::Parse {
            source_name: "rcsb_pdb".to_string(),
            detail: "missing rcsb_id in PDB entry JSON".to_string(),
        })?;
    let title = val
        .pointer("/struct/title")
        .and_then(Value::as_str)
        .map(|s| truncate_chars(s.trim(), 240))
        .unwrap_or_default();
    let experimental_method = val
        .pointer("/exptl/0/method")
        .and_then(Value::as_str)
        .map(str::to_string);
    let resolution_angstrom = val
        .pointer("/rcsb_entry_info/resolution_combined/0")
        .and_then(Value::as_f64);
    let release_date = val
        .pointer("/rcsb_accession_info/initial_release_date")
        .and_then(Value::as_str)
        .map(|s| s.get(0..10).unwrap_or(s).to_string());
    Ok(PdbEntry {
        source_url: format!("https://www.rcsb.org/structure/{pdb_id}"),
        pdb_id,
        title,
        experimental_method,
        resolution_angstrom,
        release_date,
        disclaimer: BIO_DISCLAIMER.to_string(),
    })
}

/// Fetches a protein structure entry from the RCSB PDB Data API by 4-character PDB ID.
pub async fn fetch_rcsb_pdb(fetcher: &dyn Fetcher, pdb_id: &str) -> SocialResult<PdbEntry> {
    let id = pdb_id.trim().to_ascii_uppercase();
    if id.len() != 4 || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err(SocialError::InvalidInput(format!(
            "invalid PDB ID '{pdb_id}'; expected 4 alphanumeric characters (e.g. 4HHB)"
        )));
    }
    let url = format!("https://data.rcsb.org/rest/v1/core/entry/{id}");
    let val: Value =
        fetch_json_with_retry(fetcher, api_get(url), "rcsb_pdb", API_MAX_RETRIES).await?;
    parse_rcsb_pdb_json(&val.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pubchem_compound_fixture() {
        let fixture = r#"{
            "PropertyTable": {
                "Properties": [{
                    "CID": 2244,
                    "Title": "Aspirin",
                    "MolecularFormula": "C9H8O4",
                    "MolecularWeight": "180.16",
                    "CanonicalSMILES": "CC(=O)OC1=CC=CC=C1C(=O)O",
                    "IUPACName": "2-acetyloxybenzoic acid",
                    "InChIKey": "BSYNRYMUTXBXSQ-UHFFFAOYSA-N"
                }]
            }
        }"#;
        let compounds = parse_pubchem_compound_json(fixture).expect("pubchem");
        assert_eq!(compounds.len(), 1);
        assert_eq!(compounds[0].cid, 2244);
        assert_eq!(compounds[0].molecular_formula.as_deref(), Some("C9H8O4"));
        assert_eq!(
            compounds[0].canonical_smiles.as_deref(),
            Some("CC(=O)OC1=CC=CC=C1C(=O)O")
        );
        assert!(compounds[0].source_url.ends_with("/2244"));
        assert_eq!(compounds[0].disclaimer, BIO_DISCLAIMER);
    }

    #[test]
    fn parses_uniprot_entry_fixture() {
        let fixture = r#"{
            "results": [{
                "primaryAccession": "P04637",
                "uniProtkbId": "P53_HUMAN",
                "proteinDescription": {
                    "recommendedName": {"fullName": {"value": "Cellular tumor antigen p53"}}
                },
                "genes": [{"geneName": {"value": "TP53"}}],
                "organism": {"scientificName": "Homo sapiens"},
                "comments": [{"commentType": "FUNCTION", "texts": [{"value": "Acts as a tumor suppressor."}]}],
                "uniProtKBCrossReferences": [{
                    "database": "GO",
                    "id": "GO:0003677",
                    "properties": [{"key": "GoTerm", "value": "F:DNA binding"}]
                }]
            }]
        }"#;
        let entries = parse_uniprot_json(fixture, 5).expect("uniprot");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].accession, "P04637");
        assert_eq!(entries[0].gene_names, vec!["TP53"]);
        assert_eq!(entries[0].organism.as_deref(), Some("Homo sapiens"));
        assert!(entries[0].go_terms[0].contains("DNA binding"));
        assert_eq!(entries[0].disclaimer, BIO_DISCLAIMER);
    }

    #[test]
    fn parses_chembl_molecule_and_activity_fixtures() {
        let mol_fixture = r#"{
            "molecules": [{
                "molecule_chembl_id": "CHEMBL25",
                "pref_name": "ASPIRIN",
                "molecule_type": "Small molecule",
                "max_phase": 4.0,
                "molecule_properties": {"full_molformula": "C9H8O4"},
                "molecule_structures": {"canonical_smiles": "CC(=O)Oc1ccccc1C(=O)O"}
            }]
        }"#;
        let mols = parse_chembl_molecules_json(mol_fixture, 5).expect("chembl molecules");
        assert_eq!(mols.len(), 1);
        assert_eq!(mols[0].chembl_id, "CHEMBL25");
        assert_eq!(mols[0].max_phase, Some(4.0));
        assert_eq!(mols[0].disclaimer, BIO_DISCLAIMER);

        let act_fixture = r#"{
            "activities": [{
                "target_pref_name": "Cyclooxygenase-1",
                "standard_type": "IC50",
                "standard_relation": "=",
                "standard_value": "5000",
                "standard_units": "nM"
            }]
        }"#;
        let acts = parse_chembl_activities_json(act_fixture, 5).expect("chembl activities");
        assert_eq!(acts, vec!["Cyclooxygenase-1: IC50 = 5000 nM"]);
    }

    #[test]
    fn parses_rcsb_pdb_entry_fixture() {
        let fixture = r#"{
            "rcsb_id": "4HHB",
            "struct": {"title": "THE CRYSTAL STRUCTURE OF HUMAN DEOXYHAEMOGLOBIN AT 1.74 ANGSTROMS RESOLUTION"},
            "exptl": [{"method": "X-RAY DIFFRACTION"}],
            "rcsb_entry_info": {"resolution_combined": [1.74]},
            "rcsb_accession_info": {"initial_release_date": "1984-07-17T00:00:00Z"}
        }"#;
        let entry = parse_rcsb_pdb_json(fixture).expect("rcsb pdb");
        assert_eq!(entry.pdb_id, "4HHB");
        assert_eq!(
            entry.experimental_method.as_deref(),
            Some("X-RAY DIFFRACTION")
        );
        assert_eq!(entry.resolution_angstrom, Some(1.74));
        assert_eq!(entry.release_date.as_deref(), Some("1984-07-17"));
        assert_eq!(entry.source_url, "https://www.rcsb.org/structure/4HHB");
        assert_eq!(entry.disclaimer, BIO_DISCLAIMER);
    }
}
