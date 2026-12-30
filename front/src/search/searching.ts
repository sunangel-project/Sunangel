import { gql, type OperationResult } from "@urql/vue";
import { v4 as uuidv4 } from "uuid";
import { time, spots, type Spot, type Result, searchArea } from "./state";
import { getClient } from "./graphql";

const horizonEventsCollectionQuery = `
rise {
  time
  altitude
  azimuth
}
set {
  time
  altitude
  azimuth
}
`;
const spotsSubscriptionQuery = gql`
subscription spot(
  $time: DateTime!, $timezone: TimeZone!,
  $lowerLeft: LocationIn!, $upperRight: LocationIn!,
) {
  spots(query: {
    time: $time, timezone: $timezone,
    lowerLeft: $lowerLeft, upperRight: $upperRight,
  }) {
    status
    spot {
      location {
        lat
        lon
      }
      kind
      events {
        sun {
          ${horizonEventsCollectionQuery}
        }
        moon {
          ${horizonEventsCollectionQuery}
        }
      }
    }
  }
}
`;

export function search() {
  if (spots.loading) {
    return;
  }
  spots.loading = true;

  time.time = new Date().toISOString();

  spots.spots = [];
  let { unsubscribe } = getClient().subscription(
    spotsSubscriptionQuery,
    {
      ...searchArea,
      ...time,
    },
  ).subscribe(processSubscriptionResult);

  spots.unsubscribe = unsubscribe
}

function processSubscriptionResult(result: OperationResult) {
  const resultSpots = result.data?.spots

  if (resultSpots == null) {
    console.log("response does not contain data.spots: ", result);
    return
  }

  const spot = spotFromResult(resultSpots.spot);
  spots.spots.push(spot);

  if (resultSpots.status === "FINISHED") {
    spots.loading = false;
    if (spots.unsubscribe) {
      spots.unsubscribe();
    }
  }
}

function spotFromResult(result: Result): Spot {
  const id = uuidv4();
  return { ...result, id };
}
