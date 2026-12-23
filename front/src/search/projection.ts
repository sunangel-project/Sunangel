import { ref } from "vue";
import { fromLonLat, toLonLat } from "ol/proj";

export interface Coordinates {
    lat: number,
    lon: number,
}

const projectionIdentifier = "EPSG:3857";
export const projection = ref(projectionIdentifier);

export function project(coordinates: Coordinates): number[] {
    return fromLonLat([coordinates.lon, coordinates.lat]);
}

export function invertProject(input: number[]): Coordinates {
    let out = toLonLat(input);
    return {
        lat: out[1]!,
        lon: out[0]!,
    };
}
