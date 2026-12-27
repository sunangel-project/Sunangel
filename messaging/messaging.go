package messaging

import (
	"context"
	"errors"
	"fmt"
	"os"
	"time"

	"github.com/nats-io/nats.go"
	"github.com/nats-io/nats.go/jetstream"
	"github.com/sirupsen/logrus"
)

const (
	DEFAULT_ACK_WAIT    = 30 * time.Second
	DEFAULT_MAX_DELIVER = 10
)

func SetLogLevel() error {
	levelString := os.Getenv("GO_LOG")
	if levelString == "" {
		return errors.New("env variable 'GO_LOG' is not defined")
	}

	level, err := logrus.ParseLevel(levelString)
	if err != nil {
		return fmt.Errorf("could not set log level: %w", err)
	}

	logrus.SetLevel(level)
	return nil
}

func Connect() *nats.Conn {
	natsURL := os.Getenv("NATS_HOST")
	if natsURL == "" {
		natsURL = nats.DefaultURL
	}

	nc, err := nats.Connect(natsURL)
	if err != nil {
		panic(err)
	}

	return nc
}

func JetStream(nc *nats.Conn) jetstream.JetStream {
	js, err := jetstream.New(nc)
	if err != nil {
		panic(err)
	}

	return js
}

func CreateStream(ctx context.Context, js jetstream.JetStream, name string) error {
	streamConfig := jetstream.StreamConfig{
		Name:     name,
		Subjects: []string{name, fmt.Sprintf("%s.*", name)},
	}
	_, err := js.Stream(ctx, name)
	if err != nil {
		if !errors.Is(err, jetstream.ErrStreamNotFound) {
			return err
		}

		_, err = js.CreateStream(ctx, streamConfig)
		if err != nil {
			return err
		}
	}

	return nil
}

func SetupStreams(ctx context.Context, js jetstream.JetStream, names []string) error {
	for _, name := range names {
		if err := CreateStream(ctx, js, name); err != nil {
			return fmt.Errorf("could not initialize stream '%s': %s", name, err)
		}
	}

	return nil
}

func ConnectOrCreateConsumer(
	ctx context.Context,
	stream jetstream.Stream,
	name string,
	conf jetstream.ConsumerConfig,
) (jetstream.Consumer, error) {
	cons, err := stream.CreateOrUpdateConsumer(ctx, conf)
	if err != nil {
		return nil, fmt.Errorf(
			"could not create consumer '%s' for stream '%s': %w",
			name,
			stream.CachedInfo().Config.Name,
			err,
		)
	}

	return cons, nil
}

func ConnectOrCreateKV(ctx context.Context, js jetstream.JetStream, name string) jetstream.KeyValue {
	kv, err := js.KeyValue(ctx, name)
	if err != nil {
		// TODO: check err type

		logrus.Infof("Bucket %s not found, creating", name)
		kv, err = js.CreateKeyValue(ctx, jetstream.KeyValueConfig{
			Bucket: name,
		})

		if err != nil {
			panic(err)
		}

	}

	return kv
}

func LoggedNak(
	logger *logrus.Entry,
	msg jetstream.Msg,
) {
	if err := msg.Nak(); err != nil {
		logger.WithError(err).Error("could not nak request message")
	}
}
